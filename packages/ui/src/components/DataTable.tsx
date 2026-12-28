// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  ContextType,
  KeyboardEvent,
  KeyboardEventHandler,
  Ref,
  RefCallback,
  RefObject,
} from "react";
import {
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Key, SortDescriptor } from "react-aria-components";
import {
  Cell,
  Column,
  Row,
  Table,
  TableBody,
  TableHeader,
  TableLayout,
  TableStateContext,
  Virtualizer,
} from "react-aria-components";

import { cx } from "./cx.ts";
import { keepRowOrder } from "./row-order.ts";
import { heedScrollKey, ownScrollKeys } from "./scroll-keys.ts";
import styles from "./table.module.css";

/** One column of a {@link DataTable}. */
export interface DataColumn {
  readonly id: string;
  /** The header text: a field name with its unit. */
  readonly name: string;
  /** Whether this column names the row (`rowheader`), such as x or time. One per table. */
  readonly isRowHeader?: boolean;
  /** Right-aligned with tabular figures (DL-P03, DL-P04). */
  readonly numeric?: boolean;
  /** Whether Enter (or a click) on the header sorts by this column. */
  readonly allowsSorting?: boolean;
}

/** The table's order: a column and a direction, as React Aria's `SortDescriptor`. */
export interface DataSort {
  readonly column: string;
  readonly direction: "ascending" | "descending";
}

/** One row: an ID and the text of each column, already formatted with units. */
export interface DataRow {
  readonly id: Key;
  readonly cells: Readonly<Record<string, string>>;
}

/** Props for {@link DataTable}. */
export interface DataTableProps {
  /** The table's accessible name. */
  readonly label: string;
  readonly columns: readonly DataColumn[];
  readonly rows: readonly DataRow[];
  /** The current order, shown with `aria-sort` on its header. */
  readonly sort?: DataSort | null;
  /** Called when a sortable header is pressed; the owner fetches rows in the new order. */
  readonly onSortChange?: (sort: DataSort) => void;
  /** Sees keys before the grid does: paging past the loaded rows (B04-T05). */
  readonly onKeyDownCapture?: KeyboardEventHandler<HTMLDivElement>;
  /** The element around the grid. */
  readonly containerRef?: Ref<HTMLDivElement>;
  /**
   * The row to show as selected (`aria-selected`): the shared cursor (B04-T06). The owner
   * decides it; pressing a row does not change it here.
   */
  readonly selectedKey?: Key | null;
}

/** The compact row height (design-language §7.2) in pixels, at the browser's own text size. */
const ROW_PX = 24;

/**
 * The compact row height in pixels as it is now, and the `ref` of an element of that height.
 * The layout wants pixels and the token is in rem, so with larger text the cells were higher
 * than their rows and the column headings were cut off (WCAG 1.4.4).
 */
function useRowPx(): [number, RefCallback<HTMLElement>] {
  const [px, setPx] = useState(ROW_PX);
  const measure = useCallback((element: HTMLElement | null) => {
    const observer = new ResizeObserver(([entry]) => {
      // 0 while the table is not shown.
      const height = entry?.contentRect.height ?? 0;
      if (height > 0) setPx(height);
    });
    if (element !== null) observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, []);
  return [px, measure];
}

/** The least width of a column in pixels, with short headings (React Aria's own). */
const COLUMN_PX = 75;

/**
 * The width in pixels that shows each heading in one line, by its column, and the `ref` of the
 * element they are measured in. A heading has one line, so in a narrower column its end was
 * cut off, which is where the unit is (F-248).
 */
function useHeadingPx(
  columns: readonly DataColumn[],
): readonly [ReadonlyMap<string, number>, RefObject<HTMLDivElement | null>] {
  const [px, setPx] = useState<ReadonlyMap<string, number>>(new Map());
  const headings = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const element = headings.current;
    if (element === null) return;
    // Called at once, and when the text size changes or the font has loaded.
    const observer = new ResizeObserver(() => {
      // 0 while the table is not shown.
      if (element.offsetWidth === 0) return;
      const now = new Map(
        columns.map((column, i) => [
          column.id,
          Math.ceil(element.children[i]?.getBoundingClientRect().width ?? 0),
        ]),
      );
      setPx((before) =>
        before.size === now.size &&
        [...now].every(([id, width]) => before.get(id) === width)
          ? before
          : now,
      );
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, [columns]);
  return [px, headings];
}

/** What the grid's element needs beside React Aria: both undo what they did when it goes. */
const gridRef: RefCallback<HTMLElement> = (element) => {
  const undo = [ownScrollKeys(element), keepRowOrder(element)];
  return () => {
    for (const each of undo) each?.();
  };
};

/**
 * A row's key for React Aria, always text: its table layout (react-stately 3.52.0) takes the
 * number 0 for no row at all, does not render that row when it is out of view, and so
 * leaves the focus where it was when a key goes to it (F-295).
 */
function rowKey(id: Key): string {
  return String(id);
}

/** What this file uses of React Aria's table state. */
type TableState = NonNullable<ContextType<typeof TableStateContext>>;

/**
 * Hands the table's state to {@link DataTable}, which is outside its context. Every header has
 * one, for a header that is scrolled out of view is not rendered.
 */
function KeepState({
  stateRef,
}: {
  readonly stateRef: RefObject<TableState | null>;
}) {
  const state = useContext(TableStateContext);
  useEffect(() => {
    stateRef.current = state;
  }, [stateRef, state]);
  return null;
}

/**
 * Cmd+Home and Cmd+End on a Mac: the first and last cell of the rows held. Up to 3.53.1,
 * React Aria bound Ctrl on the other systems and, on a Mac, only Option, which goes to the ends
 * of the row (F-295). 3.54.0 binds Cmd too, and the tests pass in Chromium without this; it
 * does the same thing first. Moving its own focused key makes it focus and scroll as for its
 * other keys.
 * Returns whether the event was one of the two keys.
 */
function cmdJump(event: KeyboardEvent, state: TableState | null): boolean {
  const { key, metaKey, ctrlKey, altKey, shiftKey } = event;
  if (!metaKey || ctrlKey || altKey || shiftKey) return false;
  if (key !== "Home" && key !== "End") return false;
  if (state === null) return true;
  const { collection, selectionManager } = state;
  const row =
    key === "Home" ? collection.getFirstKey() : collection.getLastKey();
  if (row === null) return true;
  const focused = selectionManager.focusedKey;
  const cells = [...(collection.getChildren?.(row) ?? [])];
  const cell = key === "Home" ? cells[0] : cells.at(-1);
  // A focused row stays a row, as with Ctrl.
  const onRow =
    focused !== null && collection.getItem(focused)?.type === "item";
  selectionManager.setFocusedKey(onRow || cell === undefined ? row : cell.key);
  return true;
}

/** Longer than React Aria takes to end a scroll by itself, 300 ms after the last movement. */
const SCROLL_ENDS_MS = 1000;

/**
 * Gives the rows their pointer events back after a scroll, if React Aria (3.54.0) has not. It
 * takes them away while the table scrolls and ends that with a timer that it sets by the wall
 * clock. When the clock is set back in between, as by a time server, the timer is not started,
 * and no row can be clicked until the next scroll (F-354). It heeds every scroll of the page, as
 * React Aria does. Returns the `ref` of an element beside the grid.
 */
function useScrollEnd(): RefObject<HTMLDivElement | null> {
  const beside = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let timer = 0;
    const onScroll = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        const rows = beside.current?.parentElement?.querySelector<HTMLElement>(
          '[role="grid"] > [role="presentation"]',
        );
        if (rows?.style.pointerEvents === "none") {
          rows.style.pointerEvents = "auto";
        }
      }, SCROLL_ENDS_MS);
    };
    const options = { capture: true, passive: true };
    document.addEventListener("scroll", onScroll, options);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("scroll", onScroll, options);
    };
  }, []);
  return beside;
}

/**
 * A data table (APG Grid) for any number of rows: only the visible rows are in the DOM
 * (React Aria `Virtualizer`), while `aria-rowcount` gives the full count. Column headers are
 * `columnheader`s and the row-header column's cells are `rowheader`s, so a screen reader
 * names each value by its row and column (A11Y-03). Arrows move between cells; PageUp and
 * PageDown move a page.
 */
export function DataTable({
  label,
  columns,
  rows,
  sort,
  onSortChange,
  onKeyDownCapture,
  containerRef,
  selectedKey,
}: DataTableProps) {
  const state = useRef<TableState | null>(null);
  const [rowPx, measureRow] = useRowPx();
  const [headingPx, headings] = useHeadingPx(columns);
  const layoutOptions = useMemo(
    () => ({ rowHeight: rowPx, headingHeight: rowPx }),
    [rowPx],
  );
  const descriptor: SortDescriptor | undefined =
    sort === undefined || sort === null
      ? undefined
      : { column: sort.column, direction: sort.direction };
  const parts = useScrollEnd();
  return (
    <div
      ref={containerRef}
      className={cx(styles.scroller)}
      onKeyDownCapture={(event) => {
        // Before the owner, who may keep the key from the grid and focus a cell itself.
        heedScrollKey(event.key);
        onKeyDownCapture?.(event);
        if (!event.defaultPrevented && cmdJump(event, state.current)) {
          event.preventDefault();
          event.stopPropagation();
        }
      }}
    >
      <div ref={measureRow} className={cx(styles.measure)} aria-hidden="true" />
      <div ref={parts} className={cx(styles.headings)} aria-hidden="true">
        <div ref={headings}>
          {columns.map((column) => (
            // Drawn by the style sheet, so that no text is on the page twice.
            <div
              key={column.id}
              data-heading={column.name}
              className={cx(styles.column, column.numeric && styles.numeric)}
            />
          ))}
        </div>
      </div>
      <Virtualizer layout={TableLayout} layoutOptions={layoutOptions}>
        <Table
          ref={gridRef}
          aria-label={label}
          className={cx(styles.table)}
          {...(descriptor === undefined ? {} : { sortDescriptor: descriptor })}
          {...(selectedKey === undefined
            ? {}
            : {
                selectionMode: "single" as const,
                selectedKeys:
                  selectedKey === null
                    ? new Set<Key>()
                    : new Set<Key>([rowKey(selectedKey)]),
              })}
          {...(onSortChange === undefined
            ? {}
            : {
                onSortChange: (next: SortDescriptor) => {
                  onSortChange({
                    column: String(next.column),
                    direction: next.direction,
                  });
                },
              })}
        >
          <TableHeader
            columns={columns}
            dependencies={[headingPx]}
            className={cx(styles.header)}
          >
            {(column) => (
              <Column
                id={column.id}
                minWidth={Math.max(COLUMN_PX, headingPx.get(column.id) ?? 0)}
                isRowHeader={column.isRowHeader ?? false}
                allowsSorting={column.allowsSorting ?? false}
                className={cx(styles.column, column.numeric && styles.numeric)}
              >
                {({ sortDirection }) => (
                  <>
                    <KeepState stateRef={state} />
                    {column.name}
                    {sortDirection !== undefined && (
                      // The direction is in aria-sort too; this arrow is for sighted users.
                      <span className={cx(styles.sort)} aria-hidden="true">
                        {sortDirection === "ascending" ? "↑" : "↓"}
                      </span>
                    )}
                  </>
                )}
              </Column>
            )}
          </TableHeader>
          <TableBody items={rows}>
            {(row) => (
              <Row
                id={rowKey(row.id)}
                columns={columns}
                className={cx(styles.row)}
              >
                {(column) => (
                  <Cell
                    className={cx(
                      styles.cell,
                      column.numeric && styles.numeric,
                    )}
                  >
                    {row.cells[column.id] ?? ""}
                  </Cell>
                )}
              </Row>
            )}
          </TableBody>
        </Table>
      </Virtualizer>
    </div>
  );
}
