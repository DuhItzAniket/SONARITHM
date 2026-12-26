// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client, CursorState, DatasetSummary } from "@sonarithm/ipc";
import { readView } from "@sonarithm/ipc";
import type { DataSort } from "@sonarithm/ui";
import { Button, DataTable } from "@sonarithm/ui";
import type { KeyboardEvent } from "react";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import { useCommand, useCommands } from "../commands/context.tsx";
import { FocusReturn, inDialog } from "../cursor/moves.ts";
import { useCursorMoves } from "../cursor/useCursorMoves.ts";
import { useLocalizer } from "../i18n.ts";
import { GoToRow } from "./GoToRow.tsx";
import type { CellPlace, TableWindow } from "./paging.ts";
import {
  WINDOW_ROWS,
  lastWindowStart,
  rangeText,
  steppedBy,
  windowOf,
  windowStart,
} from "./paging.ts";
import styles from "./table.module.css";
import { rowsUnread, tableUnread } from "./unread.ts";

/** A move to another window, from the key press until its cell has the focus. */
interface Move {
  /** The window's first row. */
  readonly start: number;
  /** The cell the focus goes to; keys pressed meanwhile change it, within the window. */
  target: CellPlace;
  /** Whether a key in the table asked for it; "Go to row…" can be asked for elsewhere. */
  readonly fromTable: boolean;
  /** Whether the person has gone elsewhere since: then it takes no focus and says nothing. */
  left: boolean;
}

/** The field a column ID sorts by (`field:<name>`, paging.ts). */
function fieldOf(column: string): string {
  return column.startsWith("field:") ? column.slice("field:".length) : column;
}

/** The focused cell's row (0-based, in the window) and column, if the focus is in a cell. */
function focusedCell(
  container: HTMLElement,
): { readonly row: number; readonly column: number } | null {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement) || !container.contains(active)) {
    return null;
  }
  const row = active.closest<HTMLElement>('[role="row"]');
  const rowIndex = Number(row?.getAttribute("aria-rowindex"));
  if (!Number.isInteger(rowIndex) || rowIndex < 2) {
    return null;
  }
  const cell = active.closest<HTMLElement>("[aria-colindex]");
  const column = Number(cell?.getAttribute("aria-colindex") ?? "1");
  // aria-rowindex 1 is the header row.
  return { row: rowIndex - 2, column: Number.isInteger(column) ? column : 1 };
}

/** The element that scrolls the rows, and a row's height in it; `null` when all rows fit. */
function scrollerOf(
  element: HTMLElement,
  count: number,
): { readonly scroller: HTMLElement; readonly rowPx: number } | null {
  const grid = element.querySelector<HTMLElement>('[role="grid"]');
  const scroller = [grid, element].find(
    (candidate) =>
      candidate !== null && candidate.scrollHeight > candidate.clientHeight,
  );
  return scroller === undefined || scroller === null
    ? null
    : // Row height is the compact row (DataTable); the header takes one row.
      { scroller, rowPx: scroller.scrollHeight / (count + 1) };
}

/** How many rows of a window of `count` PageUp and PageDown move. */
function pageRows(element: HTMLElement, count: number): number {
  const found = scrollerOf(element, count);
  return found === null
    ? count
    : Math.max(1, Math.floor(found.scroller.clientHeight / found.rowPx) - 1);
}

/**
 * Scrolls row `row` (0-based, in a window of `count` rows) near the top of the grid, so the
 * virtualizer renders it. Scrolling never moves the focus.
 */
function scrollToRow(element: HTMLElement, count: number, row: number): void {
  const found = scrollerOf(element, count);
  if (found !== null) {
    found.scroller.scrollTop = Math.max(0, (row - 1) * found.rowPx);
  }
}

/** Waits for the next frame, so the virtualizer has rendered what a scroll exposed. */
function frame(): Promise<void> {
  return new Promise((resolve) => {
    requestAnimationFrame(() => {
      resolve();
    });
  });
}

/**
 * The data table of a dataset (B04-T05; A11Y-03, keyboard-and-navigation §5.6). It holds one
 * window of rows from `table_page` (`WINDOW_ROWS`) in React Aria's Table and moves between
 * windows itself:
 *
 * - ArrowDown or PageDown on the window's last row loads the next window and focuses its
 *   first row; ArrowUp or PageUp on the first row loads the previous one and focuses its
 *   last row. The focus stays in the same column.
 * - Primary+Home and Primary+End go to the first and last cell of the whole table.
 * - A key pressed while such a move loads starts from where the move goes: the focus lands
 *   once, on the last cell asked for, and only that cell is read (F-247).
 * - A person who has left the table while a move loads stays where they are, and hears no
 *   range; the window still changes (F-247).
 * - "Go to row…" (command palette) loads the window holding a row and focuses it.
 * - Enter on a column header sorts through `table_page`, starting again at row 1.
 * - Rows that cannot be read leave the table, its order and the person where they are, and
 *   that is said, once per attempt (an error: with speech off too). With no rows to show at
 *   all, a Try again button stands in for the table.
 *
 * The row header is the true row number, so a screen reader names each cell's position in
 * the whole table; a visible line, also announced politely when the window changes, says
 * which rows are loaded. Nothing here moves the focus unasked.
 *
 * The focused row is the shared cursor (B04-T06, A11Y-11): focusing a row sends
 * `cursor_set` with origin `table`, which Rust does not announce, since the screen reader
 * reads the row. The cursor's row is shown selected. A cursor moved elsewhere (the plot)
 * brings its window in only while the focus is outside the table, so a `cursor` event never
 * moves the focus.
 */
export function DatasetTable({
  client,
  dataset,
  announcer,
  cursor,
}: {
  readonly client: Client;
  readonly dataset: DatasetSummary;
  readonly announcer: RoutedAnnouncer;
  /** The one cursor, as Rust last reported it. */
  readonly cursor: CursorState | null;
}) {
  const t = useLocalizer();
  const platform = useCommands().platform;
  const [window, setWindow] = useState<TableWindow | null>(null);
  const [sort, setSort] = useState<DataSort | null>(null);
  const [goToOpen, setGoToOpen] = useState(false);
  const container = useRef<HTMLDivElement>(null);
  // The move under way: a key pressed meanwhile starts from there, not from the window
  // still shown (F-247).
  const moving = useRef<Move | null>(null);
  const lastColumn = useRef(1);
  // The window and the order last asked for: a dataset whose rows changed under the table (a
  // chart's correction undone) is read again there, not from its start (F-246).
  const asked = useRef<{
    readonly dataset: string;
    readonly start: number;
    readonly order: DataSort | null;
  } | null>(null);
  // What the loaded rows are of, and their order: where a failed load leaves the table.
  const shown = useRef<typeof asked.current>(null);
  // What is shown of rows that could not be read, until some are.
  const [unread, setUnread] = useState<string | null>(null);
  // The window that last failed: a held key, or a cursor moving on elsewhere, says it once.
  const failed = useRef<number | null>(null);
  // Each load has a number, so a slow reply never replaces a newer one.
  const loadId = useRef(0);
  // Where the cursor is, so focus inside its row sends nothing, while a row returned to after
  // the cursor moved elsewhere sends it again (F-246).
  const { row: cursorAt, move: moveCursor } = useCursorMoves(
    client,
    dataset.id,
    cursor,
  );
  const [focusReturn] = useState(() => new FocusReturn());
  // Whether the keyboard focus is in the grid: the cursor's window waits until it leaves.
  const [focusInside, setFocusInside] = useState(false);

  const load = useCallback(
    async (
      start: number,
      order: DataSort | null,
      /** Whether nobody asked for these rows here: a failure is said once per window. */
      background = false,
    ): Promise<TableWindow> => {
      const id = ++loadId.current;
      const request = { dataset: dataset.id, start, order };
      asked.current = request;
      // A load of another window (a sort, a cursor moved elsewhere) replaces the move.
      if (moving.current?.start !== start) moving.current = null;
      /** The table stays where it is, with its order and its keys, and says so. */
      const stay = async (from: number, error: unknown): Promise<void> => {
        const move = moving.current;
        moving.current = null;
        const again = failed.current === from;
        failed.current = from;
        const say = (text: string) => {
          announcer.announce({ text, assertive: false, error: true });
        };
        const rows = shown.current;
        if (rows?.dataset !== dataset.id) {
          // Nothing of this dataset to show: never another one's rows under its name.
          setWindow(null);
          setSort(order);
          const text = tableUnread(t, error);
          setUnread(text);
          say(text);
          return;
        }
        asked.current = rows;
        setSort(rows.order);
        const to = Math.min(from + WINDOW_ROWS, dataset.rows);
        setUnread(rowsUnread(t, from + 1, to, null, error));
        if (background && again) return;
        // The "Go to row" dialog may still be giving the focus back.
        const waits = () =>
          move?.fromTable === false &&
          (document.activeElement === document.body ||
            inDialog(document.activeElement));
        for (let i = 0; i < 10 && waits(); i += 1) await frame();
        const element = container.current;
        const cell = element === null ? null : focusedCell(element);
        const row = cell === null ? null : rows.start + cell.row + 1;
        say(rowsUnread(t, from + 1, to, row, error));
      };
      try {
        const buffer = await client.binary({
          command: "table_page",
          args: {
            dataset: dataset.id,
            offset: start,
            limit: WINDOW_ROWS,
            sort:
              order === null
                ? null
                : {
                    field: fieldOf(order.column),
                    descending: order.direction === "descending",
                  },
          },
        });
        const next = windowOf(t, dataset, readView(buffer), start);
        if (id === loadId.current) {
          shown.current = request;
          failed.current = null;
          setUnread(null);
          // The order is these rows': another dataset starts without the last one's.
          setSort(order);
          setWindow(next);
        }
        return next;
      } catch (error) {
        if (id === loadId.current) await stay(start, error);
        throw error;
      }
    },
    [client, dataset, t, announcer],
  );

  useEffect(() => {
    const last = asked.current;
    const same = last?.dataset === dataset.id ? last : null;
    void load(
      Math.min(same?.start ?? 0, lastWindowStart(dataset.rows)),
      same?.order ?? null,
    ).catch(() => undefined);
  }, [load, dataset]);

  /** Loads the window that holds `target`, focuses `target` in it and says its range. */
  const moveTo = useCallback(
    (target: CellPlace, fromTable: boolean) => {
      const start = windowStart(target.row);
      if (moving.current?.start === start) {
        // That window is on its way: only the cell is another.
        moving.current.target = target;
        return;
      }
      const move: Move = { start, target, fromTable, left: false };
      moving.current = move;
      void load(start, sort).then(
        () => {
          // A click beside the controls gives the focus to nothing. Asked before the rows are
          // drawn, since a focused row that goes with the old window does the same.
          if (
            fromTable &&
            container.current?.contains(document.activeElement) !== true
          ) {
            move.left = true;
          }
        },
        () => undefined,
      );
    },
    [load, sort],
  );

  // Whether the person leaves the table, or comes back, while a move is under way.
  useEffect(() => {
    const onFocusIn = (event: FocusEvent) => {
      const move = moving.current;
      const element = container.current;
      if (move === null || !(event.target instanceof Node)) return;
      if (element?.contains(event.target) === true) {
        move.left = false;
      } else if (
        move.fromTable ||
        // Not the "Go to row" dialog giving the focus back as it closes.
        (event.relatedTarget instanceof Element &&
          !inDialog(event.relatedTarget))
      ) {
        move.left = true;
      }
    };
    document.addEventListener("focusin", onFocusIn);
    return () => {
      document.removeEventListener("focusin", onFocusIn);
    };
  }, []);

  // Once a window has rendered, put the focus where the move asked for it, and say which rows
  // are shown.
  useEffect(() => {
    const move = moving.current;
    const element = container.current;
    if (window === null || element === null || move?.start !== window.start) {
      return;
    }
    const rowOf = () =>
      Math.min(move.target.row - window.start, window.rows.length - 1);
    void (async () => {
      for (let attempt = 0; attempt < 5; attempt += 1) {
        // Again on each attempt: the browser or the grid may have scrolled back to the
        // focused cell, whose element now shows another row (F-247).
        scrollToRow(element, window.rows.length, rowOf());
        await frame();
        // Done, or a newer move has its own focus to give.
        if (moving.current !== move) return;
        if (move.left) break;
        const rowElement = element.querySelector<HTMLElement>(
          `[role="row"][aria-rowindex="${String(rowOf() + 2)}"]`,
        );
        const cell =
          rowElement?.querySelector<HTMLElement>(
            `[aria-colindex="${String(move.target.column)}"]`,
          ) ?? rowElement;
        if (cell !== null) {
          // Scrolled now, not by the focus: WebKit does that later, and by then the next move
          // may have scrolled elsewhere (F-247).
          cell.focus({ preventScroll: true });
          cell.scrollIntoView({ block: "nearest", inline: "nearest" });
          break;
        }
      }
      moving.current = null;
      if (move.left) return;
      announcer.announce({
        text: rangeText(t, window.start, window.rows.length, dataset.rows),
        assertive: false,
        // Each page replaces the last window in the history (keyboard §9.1).
        live: "table-window",
      });
    })();
  }, [window, announcer, dataset.rows, t]);

  const onKeyDownCapture = (event: KeyboardEvent<HTMLDivElement>) => {
    const element = container.current;
    if (element === null || window === null) {
      return;
    }
    const cell = focusedCell(element);
    if (cell === null) {
      return;
    }
    const under = moving.current;
    lastColumn.current = under?.target.column ?? cell.column;
    const primary = platform === "mac" ? event.metaKey : event.ctrlKey;
    const lastRow = window.rows.length - 1;
    const last = lastWindowStart(dataset.rows);
    // Whether the whole-table jump to `start` is the table's to make: another window is
    // shown, or a move is under way.
    const elsewhere = (start: number) =>
      window.start !== start || under !== null;
    let target: CellPlace | null = null;
    if (primary && event.key === "Home" && elsewhere(0)) {
      target = { row: 0, column: 1 };
    } else if (primary && event.key === "End" && elsewhere(last)) {
      target = { row: dataset.rows - 1, column: window.columns.length };
    } else if (under !== null) {
      if (!event.ctrlKey && !event.metaKey && !event.altKey) {
        target = steppedBy(event.key, under.target, {
          rows: dataset.rows,
          columns: window.columns.length,
          page: pageRows(element, window.rows.length),
        });
      }
    } else if (
      !primary &&
      (event.key === "ArrowDown" || event.key === "PageDown") &&
      cell.row === lastRow &&
      window.start < last
    ) {
      target = { row: window.start + WINDOW_ROWS, column: cell.column };
    } else if (
      !primary &&
      (event.key === "ArrowUp" || event.key === "PageUp") &&
      cell.row === 0 &&
      window.start > 0
    ) {
      target = { row: window.start - 1, column: cell.column };
    }
    if (target !== null) {
      event.preventDefault();
      event.stopPropagation();
      // A held key does not try the same rows again; pressing it again does.
      if (event.repeat && failed.current === windowStart(target.row)) return;
      moveTo(target, true);
    }
  };

  // The cursor's row on this dataset, and where it sits in the loaded window.
  const cursorRow =
    cursor?.dataset === dataset.id && cursor.row !== null ? cursor.row : null;
  const selectedPosition =
    cursorRow === null || window === null
      ? -1
      : window.datasetRows.indexOf(cursorRow);
  const selectedKey =
    window === null || selectedPosition < 0
      ? null
      : window.start + selectedPosition;

  // A cursor moved from elsewhere brings its window in, unsorted, while the focus is not in
  // the table: swapping the window under a focused cell would drop the focus.
  useEffect(() => {
    const element = container.current;
    if (
      cursorRow === null ||
      cursor?.origin === "table" ||
      window === null ||
      sort !== null ||
      selectedPosition >= 0 ||
      focusInside ||
      element?.contains(document.activeElement) === true
    ) {
      return;
    }
    void load(windowStart(cursorRow), null, true).catch(() => undefined);
  }, [
    cursorRow,
    cursor?.origin,
    window,
    sort,
    selectedPosition,
    focusInside,
    load,
  ]);

  // A cursor moved elsewhere scrolls its row into view, while the focus is outside the
  // table; scrolling is not a focus move.
  useEffect(() => {
    const element = container.current;
    if (
      element === null ||
      window === null ||
      selectedPosition < 0 ||
      cursor?.origin === "table" ||
      focusInside
    ) {
      return;
    }
    scrollToRow(element, window.rows.length, selectedPosition);
  }, [window, selectedPosition, cursor?.seq, cursor?.origin, focusInside]);

  // Sends the focused row as the cursor (origin `table`) whenever the focus lands on
  // another row: the focus moves, the cursor follows (keyboard §5.6). A dialog giving the
  // focus back is not a move. A layout effect, so the listener knows the newest cursor.
  useLayoutEffect(() => {
    const element = container.current;
    if (element === null || window === null) {
      return;
    }
    const onFocusIn = () => {
      const cell = focusedCell(element);
      const row = cell === null ? undefined : window.datasetRows[cell.row];
      if (row === undefined) {
        return;
      }
      const givenBack = focusReturn.came(row);
      if (!givenBack && cursorAt() !== row) {
        void moveCursor(row, "table");
      }
    };
    const onFocusOut = (event: FocusEvent) => {
      focusReturn.left(event.relatedTarget);
      if (
        !(event.relatedTarget instanceof Node) ||
        !element.contains(event.relatedTarget)
      ) {
        setFocusInside(false);
      }
    };
    const onFocusEnter = () => {
      setFocusInside(true);
      onFocusIn();
    };
    element.addEventListener("focusin", onFocusEnter);
    element.addEventListener("focusout", onFocusOut);
    return () => {
      element.removeEventListener("focusin", onFocusEnter);
      element.removeEventListener("focusout", onFocusOut);
    };
  }, [cursorAt, moveCursor, focusReturn, window]);

  useCommand("table.goToRow", () => {
    setGoToOpen(true);
  });

  const onSortChange = (next: DataSort) => {
    setSort(next);
    const header = window?.columns.find((c) => c.id === next.column)?.name;
    void load(0, next).then(
      () => {
        if (header !== undefined) {
          announcer.announce({
            text: t.format(
              next.direction === "ascending"
                ? "ui-table-sorted-ascending"
                : "ui-table-sorted-descending",
              { field: header },
            ),
            assertive: false,
          });
        }
      },
      () => undefined,
    );
  };

  if (dataset.rows === 0) {
    return <p className={styles.status}>{t.format("ui-table-no-rows")}</p>;
  }
  return (
    <div className={styles.table} data-scope="table">
      <p className={styles.status}>
        {window !== null
          ? rangeText(t, window.start, window.rows.length, dataset.rows)
          : (unread ?? t.format("ui-table-loading"))}
      </p>
      {window !== null && unread !== null && (
        <p className={styles.failure}>{unread}</p>
      )}
      {window === null && unread !== null && (
        // Kept while it tries again, so the focus stays; the first cell has it afterwards.
        <Button
          onPress={() => {
            moveTo({ row: asked.current?.start ?? 0, column: 1 }, false);
          }}
        >
          {t.format("ui-table-try-again")}
        </Button>
      )}
      {window !== null && (
        <DataTable
          label={t.format("ui-table-label", { name: dataset.name })}
          columns={window.columns}
          rows={window.rows}
          sort={sort}
          onSortChange={onSortChange}
          onKeyDownCapture={onKeyDownCapture}
          containerRef={container}
          selectedKey={selectedKey}
        />
      )}
      <GoToRow
        isOpen={goToOpen}
        onOpenChange={setGoToOpen}
        total={dataset.rows}
        onGo={(row) => {
          moveTo({ row: row - 1, column: lastColumn.current }, false);
        }}
      />
    </div>
  );
}
