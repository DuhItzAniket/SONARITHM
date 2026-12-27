// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  ChartImageInfo,
  ChartPointInfo,
  Client,
  CorrectionsState,
  CursorOrigin,
  CursorState,
  DatasetSummary,
  ImportPreview,
  PointEdit,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";
import type { DataSort, OverlayPoint } from "@sonarithm/ui";
import {
  Button,
  DataTable,
  DialogActions,
  ModalDialog,
  NumberField,
  Option,
  PointOverlay,
  Select,
  Switch,
  TextField,
  focusInView,
} from "@sonarithm/ui";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { FocusReturn } from "../cursor/moves.ts";
import { useCursorMoves } from "../cursor/useCursorMoves.ts";
import { useLocalizer } from "../i18n.ts";
import { revealBand } from "../table/reveal.ts";
import styles from "./points.module.css";
import type { Choice, Column } from "./model.ts";
import {
  COLUMNS,
  NOT_A_CHART,
  markKind,
  movedSince,
  nextLowest,
  parseX,
  pointRows,
  sortPoints,
  xText,
  yText,
} from "./model.ts";

/** The most points the view loads (the app core sends at most 2 000 per page). */
const MAX_POINTS = 10_000;
/** The app core's code for an export file that exists and was not to be replaced. */
const FILE_EXISTS = "SNR-APP-023";
const PAGE = 2_000;

/** One reading of a chart's points: `image` only when it was asked for. */
interface Reading {
  readonly image?: ChartImageInfo | null;
  readonly editable: boolean;
  readonly total: number;
  readonly points: readonly ChartPointInfo[];
}

/**
 * Every point, page by page (at most MAX_POINTS). The image comes with the first load only:
 * it does not change while the chart is open (ADR-0017 "Chart points and edits").
 */
async function readPoints(
  client: Client,
  dataset: string,
  withPicture: boolean,
): Promise<Reading> {
  const points: ChartPointInfo[] = [];
  let first: Omit<Reading, "points"> | null = null;
  let offset = 0;
  for (;;) {
    const page = await client.call({
      command: "chart_points",
      args: {
        dataset,
        offset,
        limit: PAGE,
        image: withPicture && offset === 0,
      },
    });
    first ??= {
      ...(withPicture ? { image: page.image } : {}),
      editable: page.editable,
      total: page.total,
    };
    points.push(...page.points);
    offset += page.points.length;
    if (
      page.points.length === 0 ||
      offset >= page.total ||
      offset >= MAX_POINTS
    ) {
      return { ...first, points };
    }
  }
}

const HEADERS: Readonly<Record<Column, string>> = {
  point: "ui-points-column-point",
  series: "ui-points-column-series",
  x: "ui-points-column-x",
  y: "ui-points-column-y",
  provenance: "ui-table-provenance",
  lowest: "ui-points-column-lowest",
};

/** A failure, said once by its alert; the key makes a repeat be said again. */
interface Failure {
  readonly text: string;
  readonly key: number;
}

/** The height of a row in the grid of `count` points: the header takes one row too. */
function rowHeight(grid: HTMLElement, count: number): number {
  // The grid is higher than a few rows, so its own height does not tell.
  const rows = grid.firstElementChild ?? grid;
  return rows.scrollHeight / (count + 1);
}

/** Scrolls the grid, and nothing around it, until row `at` is in view below the header. */
function scrollToRow(grid: HTMLElement, count: number, at: number): void {
  const rowPx = rowHeight(grid, count);
  const top = at * rowPx;
  const room = grid.clientHeight - 2 * rowPx;
  if (grid.scrollTop > top) grid.scrollTop = top;
  else if (grid.scrollTop < top - room) grid.scrollTop = top - room;
}

/**
 * Brings the place of row `at` into view in the grid and in every region around it. The
 * virtualized table renders only the rows inside the window, so a row must be there before
 * it can take the focus (F-295). Scrolling never moves the focus.
 */
function showRow(box: HTMLElement, count: number, at: number): void {
  const grid = box.querySelector<HTMLElement>('[role="grid"]');
  if (grid === null) return;
  scrollToRow(grid, count, at);
  const rowPx = rowHeight(grid, count);
  revealBand(grid, (at + 1) * rowPx - grid.scrollTop, rowPx);
}

/** The file name of a typed path, never its folder (rule 9). */
function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/**
 * The correction view (C02-T11; ADR-0017 "Chart points and edits", keyboard §5.12): a
 * chart dataset's points, after its corrections, on its image and in a table.
 *
 * - **The overlay** (raster charts only): the image with a mark per point, its shape by
 *   provenance; a click chooses the nearest point. The table is the keyboard's way.
 * - **The table:** each point's ID, series, x, value, provenance in the words speech uses,
 *   and whether it is in its series' lowest-confidence stretch. Enter on a header sorts;
 *   sorting by provenance puts the least certain points first. The focused row is the shared
 *   cursor: focusing it plays the point's cue, and the screen reader reads the row.
 * - **The selected point** is the one last focused or clicked here, at once, or the one the
 *   cursor was moved to elsewhere since; the form, the selected row and the overlay's ring
 *   all show it, and only it is edited (F-246). It can be given a new value or deleted, and
 *   a point added to a series. Each change is one undoable correction, and the corrected point is
 *   said from the new reading, "Rain#4: 64, edited".
 * - **The correction file** exports and imports, with a preview of what an import does.
 */
export function PointsView({
  client,
  dataset,
  announcer,
  cursor,
  nextLowestRequest,
  tableFocusRequest,
}: {
  readonly client: Client;
  readonly dataset: DatasetSummary;
  readonly announcer: Announcer;
  /** The one cursor, as Rust last reported it. */
  readonly cursor: CursorState | null;
  /** Changes when "Next point of lowest confidence" runs; 0 at first. */
  readonly nextLowestRequest: number;
  /** Changes when the palette's "Points" runs: the focus moves into the table. */
  readonly tableFocusRequest: number;
}) {
  const t = useLocalizer();
  const [points, setPoints] = useState<readonly ChartPointInfo[] | null>(null);
  const [total, setTotal] = useState(0);
  const [image, setImage] = useState<ChartImageInfo | null>(null);
  const [editable, setEditable] = useState(false);
  const [notChart, setNotChart] = useState(false);
  const [loadFailed, setLoadFailed] = useState(false);
  const [sort, setSort] = useState<DataSort | null>(null);
  const [failure, setFailureState] = useState<Failure | null>(null);
  const failures = useRef(0);
  const setFailure = useCallback((text: string | null) => {
    failures.current += 1;
    setFailureState(text === null ? null : { text, key: failures.current });
  }, []);
  const [newValue, setNewValue] = useState(Number.NaN);
  const [addSeries, setAddSeries] = useState<string | null>(null);
  const [addX, setAddX] = useState("");
  const [addY, setAddY] = useState(Number.NaN);
  const [exportPath, setExportPath] = useState("");
  const [notes, setNotes] = useState(true);
  const [withImage, setWithImage] = useState(false);
  // The export file that exists: asked about before it is replaced (Cancel is the default),
  // as the audio export asks (ADR-0033); never replaced unasked.
  const [replacing, setReplacing] = useState<string | null>(null);
  const keepFile = () => {
    setReplacing(null);
  };
  const [importPath, setImportPath] = useState("");
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  // A press while a correction is under way does nothing; no button is disabled under the
  // focus (the #517 review of C02-T11).
  const busy = useRef(false);
  // The point to focus once the points are read again (after a delete).
  const refocus = useRef<{ id: string; deleted: string } | null>(null);
  // Bumped once the new points are shown, so the refocus runs after their render.
  const [focusRequest, setFocusRequest] = useState(0);
  const container = useRef<HTMLDivElement>(null);
  // The table's box: its rows' focus moves the cursor, and the cursor scrolls it.
  const tableBox = useRef<HTMLDivElement>(null);
  const { row: cursorAt, move: moveCursor } = useCursorMoves(
    client,
    dataset.id,
    cursor,
  );
  const [focusReturn] = useState(() => new FocusReturn());
  // The point chosen here or, once adopted below, by a cursor move elsewhere.
  const [choice, setChoice] = useState<Choice | null>(null);
  // The last report that someone moved the cursor. Rust's own reports (no origin) follow the
  // data under the cursor: they choose no point.
  const [moved, setMoved] = useState(cursor);
  if (
    cursor !== null &&
    cursor.seq !== moved?.seq &&
    (moved === null || cursor.origin !== null)
  ) {
    setMoved(cursor);
  }
  // Whether the corrections changed since the points were read: a row number of the cursor's
  // may not be the row of the same point here.
  const [stale, setStale] = useState(false);
  const loadId = useRef(0);

  const message = (error: unknown) =>
    error instanceof Error ? error.message : String(error);

  // Shows a reading, unless a newer one was asked for since.
  const show = useCallback((reading: Reading, id: number) => {
    if (id !== loadId.current) return;
    if (reading.image !== undefined) setImage(reading.image);
    setEditable(reading.editable);
    setTotal(reading.total);
    setStale(false);
    setPoints(reading.points);
  }, []);

  // Reads the points again and shows them; a newer load replaces an older one. `then` runs
  // with the new points in the same render, so nothing is shown between the two.
  const load = useCallback(
    async (then?: (after: readonly ChartPointInfo[]) => void) => {
      const id = ++loadId.current;
      const reading = await readPoints(client, dataset.id, false);
      show(reading, id);
      then?.(reading.points);
    },
    [client, dataset.id, show],
  );

  // The view is keyed by the dataset (App), so its state starts empty for each one.
  useEffect(() => {
    const id = ++loadId.current;
    readPoints(client, dataset.id, true).then(
      (reading) => {
        show(reading, id);
      },
      (error: unknown) => {
        // Only "not a chart" says so; anything else is a failure to load (rule 7: never
        // claim the data is something it is not).
        if (error instanceof IpcFailure && error.code === NOT_A_CHART) {
          setNotChart(true);
        } else {
          setLoadFailed(true);
          setFailure(message(error));
        }
      },
    );
  }, [client, dataset.id, show, setFailure]);

  // Read the points again whenever the corrections change, whoever changed them: an edit
  // here, an undo or redo, an import (`corrections_changed`).
  useEffect(
    () =>
      client.subscribe("app", (event) => {
        if (
          event.event === "corrections_changed" &&
          event.dataset === dataset.id
        ) {
          setStale(true);
          if (!busy.current) load().catch(() => undefined);
        }
      }),
    [client, dataset.id, load],
  );

  // A cursor moved elsewhere since the last choice chooses its point, by ID, once the points
  // here are the ones its row number counts. Until then no point is selected: an edit never
  // falls on a guess (F-246).
  const elsewhere = movedSince(choice, moved);
  if (elsewhere && moved !== null && points !== null && !stale) {
    const at = moved.dataset === dataset.id ? moved.row : null;
    setChoice({
      id: points.find((p) => p.row === at)?.id ?? null,
      seq: moved.seq,
    });
  }
  const selected = elsewhere
    ? null
    : (points?.find((p) => p.id === choice?.id) ?? null);

  // The newest report, for a move the app core refused: the choice made here still stands.
  const seen = useRef(0);
  useLayoutEffect(() => {
    seen.current = cursor?.seq ?? 0;
  }, [cursor]);
  // Chooses `point` at once, and moves the cursor there.
  const choose = useCallback(
    (point: ChartPointInfo, origin: CursorOrigin) => {
      const made: Choice = { id: point.id, seq: null };
      setChoice(made);
      void moveCursor(point.row, origin).then((seq) => {
        setChoice((now) =>
          now === made ? { id: point.id, seq: seq ?? seen.current } : now,
        );
      });
    },
    [moveCursor],
  );

  // Focuses point `id`'s row header (or the first row's), once the table renders it: the
  // virtualized table may need a frame or two after a scroll. A palette command that
  // switches to this tab moves the focus here, never leaving it on the page (the
  // cross-lane review of C02-T11). `from` had the focus when the command ran: once the person
  // has moved it anywhere else, the command is too late and leaves it there (F-246). `now`
  // makes the first attempt at once, for a caller that speaks after it.
  const focusRow = useCallback(
    (id: string | null, from: Element | null, now = false) => {
      let tries = 0;
      const attempt = () => {
        const active = document.activeElement;
        if (active !== from && active !== null && active !== document.body) {
          return;
        }
        const box = tableBox.current;
        if (box === null || points === null) return;
        const order = sortPoints(points, sort);
        const at = Math.max(
          id === null ? 0 : order.findIndex((p) => p.id === id),
          0,
        );
        const cell = box.querySelector<HTMLElement>(
          `[role="row"][aria-rowindex="${String(at + 2)}"] [role="rowheader"]`,
        );
        if (cell !== null) {
          focusInView(cell);
        } else if (++tries < 10) {
          // Not on the page: its place is outside the window, or out of view in the grid.
          showRow(box, order.length, at);
          requestAnimationFrame(attempt);
        }
      };
      if (now) attempt();
      else requestAnimationFrame(attempt);
    },
    [points, sort],
  );

  // After a delete, the next point's row (or the previous) takes the focus, and it is said.
  useEffect(() => {
    const target = refocus.current;
    if (target === null || points === null) return;
    refocus.current = null;
    focusRow(target.id, document.activeElement, true);
    announcer.announce({
      text: t.format("ui-points-deleted-next", {
        point: target.deleted,
        next: target.id,
      }),
      assertive: false,
    });
  }, [focusRequest, points, announcer, t, focusRow]);

  // The rows can change under a focused row: an undo puts a point back above it, or takes the
  // focused one away, and React Aria gives the focus to its neighbour a little later. Either
  // way the row with the focus could then be out of view (F-295).
  useEffect(() => {
    if (points === null) return;
    let frame = 0;
    let tries = 0;
    const attempt = () => {
      const active = document.activeElement;
      const cell =
        active instanceof HTMLElement &&
        tableBox.current?.contains(active) === true
          ? active.closest<HTMLElement>('[role="rowheader"], [role="gridcell"]')
          : null;
      if (cell !== null) {
        focusInView(cell);
      } else if (
        // Nothing has the focus while the row that had it is gone.
        (active === null || active === document.body) &&
        ++tries < 10
      ) {
        frame = requestAnimationFrame(attempt);
      }
    };
    frame = requestAnimationFrame(attempt);
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [points]);

  // "Points" from the palette: the selected point's row, else the first.
  const lastFocus = useRef(tableFocusRequest);
  // Where the focus was when it was asked for: the points may still be loading.
  const askedFrom = useRef<{ readonly element: Element | null } | null>(null);
  useEffect(() => {
    if (tableFocusRequest === lastFocus.current) return;
    askedFrom.current ??= { element: document.activeElement };
    if (points === null) return;
    const from = askedFrom.current.element;
    askedFrom.current = null;
    lastFocus.current = tableFocusRequest;
    focusRow(selected?.id ?? null, from);
  }, [tableFocusRequest, points, selected, focusRow]);

  // "Next point of lowest confidence": the next point in a stretch after the cursor.
  const lastRequest = useRef(nextLowestRequest);
  const lowestFrom = useRef<{ readonly element: Element | null } | null>(null);
  useEffect(() => {
    if (nextLowestRequest === lastRequest.current) return;
    lowestFrom.current ??= { element: document.activeElement };
    if (points === null) return;
    const from = lowestFrom.current.element;
    lowestFrom.current = null;
    lastRequest.current = nextLowestRequest;
    const next = nextLowest(points, cursorAt());
    if (next === null) {
      announcer.announce({
        text: t.format("ui-points-no-lowest"),
        assertive: false,
      });
      return;
    }
    // Said by the app core, as a move on the plot is. Its row taking the focus chooses the
    // point, or the app core's report does if the row is still out of view.
    void moveCursor(next.row, "plot");
    focusRow(next.id, from);
  }, [nextLowestRequest, points, cursorAt, moveCursor, announcer, t, focusRow]);

  // A cursor moved from elsewhere (the plot, "Next point of lowest confidence") scrolls its
  // row into view, so the virtualized table renders it; scrolling never moves the focus.
  useEffect(() => {
    const grid = tableBox.current?.querySelector<HTMLElement>('[role="grid"]');
    if (
      grid === null ||
      grid === undefined ||
      selected === null ||
      points === null ||
      cursor?.origin === "table"
    ) {
      return;
    }
    // The nearest box that scrolls (the grid's own, a panel, else the page): the table
    // renders only the rows in view, so the selected row must come into view to exist.
    let scroller: Element | null = grid;
    while (scroller !== null) {
      const overflow = getComputedStyle(scroller).overflowY;
      if (
        (overflow === "auto" || overflow === "scroll") &&
        scroller.scrollHeight > scroller.clientHeight
      ) {
        break;
      }
      scroller = scroller.parentElement;
    }
    const page = document.scrollingElement ?? document.documentElement;
    const box = scroller ?? page;
    const view =
      box === page
        ? { top: 0, bottom: window.innerHeight }
        : box.getBoundingClientRect();
    const at = sortPoints(points, sort).findIndex((p) => p.id === selected.id);
    if (box === grid) {
      scrollToRow(grid, points.length, at);
      return;
    }
    const rowPx = rowHeight(grid, points.length);
    const top = grid.getBoundingClientRect().top + (at + 1) * rowPx;
    if (top < view.top) {
      box.scrollTop -= view.top - top;
    } else if (top + rowPx > view.bottom) {
      box.scrollTop += top + rowPx - view.bottom;
    }
  }, [selected, points, sort, cursor?.seq, cursor?.origin]);

  // The focused row is the selected point and the cursor: its cue plays, and the screen
  // reader reads the row (a listener, as the dataset table's). A layout effect, so the
  // listener never knows less than the row it hears from.
  useLayoutEffect(() => {
    const element = tableBox.current;
    if (element === null) return;
    const onFocusIn = (event: FocusEvent) => {
      const row = (event.target as Element).closest<HTMLElement>(
        '[role="row"]',
      );
      // aria-rowindex 1 is the header row; the others follow the table's order.
      const index = Number(row?.getAttribute("aria-rowindex")) - 2;
      const point =
        points === null || !Number.isInteger(index)
          ? undefined
          : sortPoints(points, sort)[index];
      if (point === undefined) return;
      const givenBack = focusReturn.came(point.id);
      if (givenBack || cursorAt() === point.row) {
        // The cursor stays, but the screen reader has read this row: it is the point.
        setChoice((now) =>
          now?.id === point.id ? now : { id: point.id, seq: cursor?.seq ?? 0 },
        );
      } else {
        choose(point, "table");
      }
    };
    const onFocusOut = (event: FocusEvent) => {
      focusReturn.left(event.relatedTarget);
    };
    element.addEventListener("focusin", onFocusIn);
    element.addEventListener("focusout", onFocusOut);
    return () => {
      element.removeEventListener("focusin", onFocusIn);
      element.removeEventListener("focusout", onFocusOut);
    };
  }, [points, sort, cursor, cursorAt, choose, focusReturn]);

  const pointName = (edit: PointEdit) =>
    edit.op === "add" ? edit.series : edit.point;

  /**
   * Writes the correction file to `path`. Without `overwrite`, an existing file is refused
   * (`SNR-APP-023`) and the person is asked before it is replaced.
   */
  const exportTo = (path: string, overwrite: boolean) => {
    client
      .call({
        command: "corrections_export",
        args: {
          dataset: dataset.id,
          path,
          notes,
          includeImage: withImage,
          overwrite,
        },
      })
      .then(() => {
        setFailure(null);
        announcer.announce({
          text: t.format("ui-points-exported", { name: fileName(path) }),
          assertive: false,
        });
      })
      .catch((error: unknown) => {
        if (error instanceof IpcFailure && error.code === FILE_EXISTS) {
          setReplacing(path);
        } else {
          setFailure(message(error));
        }
      });
  };

  /**
   * Applies one correction, reads the points again and says what changed: the corrected
   * point from the new reading, or, when the edit did not apply (`SNR-ENG-386`), why.
   * `said` returns `null` when something else says it (a delete moves the focus).
   */
  const correct = (
    edit: PointEdit,
    label: string,
    said: (after: readonly ChartPointInfo[]) => string | null,
  ) => {
    if (busy.current) return;
    busy.current = true;
    client
      .call({
        command: "chart_point_edit",
        args: { dataset: dataset.id, edit, label },
      })
      .then(async (state: CorrectionsState) => {
        // The edit just made is the document's last; it may not have applied.
        const document = JSON.parse(state.text) as {
          readonly edits?: readonly { readonly id?: string }[];
        };
        const newest = document.edits?.at(-1)?.id;
        await load((after) => {
          setFailure(null);
          if (newest !== undefined && state.notApplied.includes(newest)) {
            setFailure(
              t.format("ui-points-not-applied", { point: pointName(edit) }),
            );
          } else {
            const text = said(after);
            if (text !== null) announcer.announce({ text, assertive: false });
          }
        });
      })
      .catch((error: unknown) => {
        refocus.current = null;
        setFailure(message(error));
      })
      .finally(() => {
        busy.current = false;
      });
  };

  if (loadFailed && points === null) {
    return (
      <>
        <p className={styles.status}>{t.format("ui-points-load-failed")}</p>
        {failure !== null && (
          <p key={failure.key} role="alert" className={styles.failure}>
            {failure.text}
          </p>
        )}
      </>
    );
  }
  if (notChart) {
    return <p className={styles.status}>{t.format("ui-points-not-chart")}</p>;
  }
  if (points === null) {
    return <p className={styles.status}>{t.format("ui-points-loading")}</p>;
  }
  if (points.length === 0) {
    return <p className={styles.status}>{t.format("ui-points-none")}</p>;
  }

  const sorted = sortPoints(points, sort);
  const series = [...new Set(points.map((p) => p.series))];
  // What stands for the selected point when there is none to edit.
  const noPoint =
    typeof choice?.id !== "string" || elsewhere
      ? t.format("ui-points-none-selected")
      : t.format("ui-points-gone", { point: choice.id });
  const overlay: OverlayPoint[] = points.flatMap((p) =>
    p.at === null
      ? []
      : [
          {
            id: p.id,
            at: [p.at[0], p.at[1]] as const,
            kind: markKind(p.provenance),
          },
        ],
  );

  return (
    <div ref={container} className={styles.points} data-scope="table">
      {image !== null && (
        <PointOverlay
          src={image.image}
          width={image.widthPx}
          height={image.heightPx}
          label={t.format("ui-points-overlay", {
            name: dataset.name,
            count: { number: overlay.length },
          })}
          points={overlay}
          selected={selected?.id ?? null}
          onSelect={(id) => {
            const point = points.find((p) => p.id === id);
            if (point !== undefined) choose(point, "plot");
          }}
        />
      )}
      <p className={styles.status}>
        {t.format("ui-points-shown", {
          shown: { number: points.length },
          total: { number: total },
        })}
      </p>
      {!editable && (
        <p className={styles.status}>{t.format("ui-points-read-only")}</p>
      )}
      <div ref={tableBox}>
        <DataTable
          label={t.format("ui-points-label", { name: dataset.name })}
          columns={COLUMNS.map((id) => ({
            id,
            name: t.format(HEADERS[id]),
            isRowHeader: id === "point",
            numeric: id === "y",
            allowsSorting: id !== "point",
          }))}
          rows={pointRows(t, sorted)}
          sort={sort}
          onSortChange={(next) => {
            setSort(next);
            // Said as the dataset table says it (keyboard §5.6).
            announcer.announce({
              text: t.format(
                next.direction === "ascending"
                  ? "ui-table-sorted-ascending"
                  : "ui-table-sorted-descending",
                { field: t.format(HEADERS[next.column as Column]) },
              ),
              assertive: false,
            });
          }}
          selectedKey={selected?.id ?? null}
        />
      </div>
      {editable && (
        <>
          <section
            aria-label={t.format("ui-points-selected")}
            className={styles.section}
          >
            <h3 className={styles.heading}>{t.format("ui-points-selected")}</h3>
            {/* The form stays when its point is gone, so the focus in it is never dropped to
                the page; a press then edits nothing and says why. */}
            {typeof choice?.id !== "string" ? (
              <p className={styles.status}>{noPoint}</p>
            ) : (
              <form
                className={styles.row}
                onSubmit={(event) => {
                  event.preventDefault();
                  if (selected === null) {
                    setFailure(noPoint);
                    return;
                  }
                  if (!Number.isFinite(newValue) || busy.current) return;
                  const y = newValue;
                  const id = selected.id;
                  correct(
                    { op: "move", point: id, was: selected.y, y },
                    t.format("ui-points-undo-move", {
                      point: id,
                      value: yText(t, y),
                    }),
                    (after) => {
                      const now = after.find((p) => p.id === id);
                      return t.format("ui-points-edited", {
                        point: id,
                        value: yText(t, now?.y ?? y),
                      });
                    },
                  );
                  setNewValue(Number.NaN);
                }}
              >
                <p className={styles.current}>
                  {selected === null
                    ? noPoint
                    : `${selected.id}: ${xText(t, selected.x)}, ${yText(t, selected.y)}`}
                </p>
                <NumberField
                  label={t.format("ui-points-new-value")}
                  value={newValue}
                  onChange={setNewValue}
                />
                <Button type="submit">{t.format("ui-points-correct")}</Button>
                <Button
                  onPress={() => {
                    if (selected === null) {
                      setFailure(noPoint);
                      return;
                    }
                    if (busy.current) return;
                    const id = selected.id;
                    // The next row in the table's order, else the previous one.
                    const order = sortPoints(points, sort);
                    const at = order.findIndex((p) => p.id === id);
                    const neighbour = order[at + 1] ?? order[at - 1];
                    correct(
                      { op: "delete", point: id, was: selected.y },
                      t.format("ui-points-undo-delete", { point: id }),
                      (after) => {
                        const next = after.find((p) => p.id === neighbour?.id);
                        if (next === undefined) {
                          return t.format("ui-points-deleted", { point: id });
                        }
                        choose(next, "table");
                        refocus.current = { id: next.id, deleted: id };
                        setFocusRequest((n) => n + 1);
                        return null;
                      },
                    );
                  }}
                >
                  {t.format("ui-points-delete")}
                </Button>
              </form>
            )}
          </section>
          <section
            aria-label={t.format("ui-points-add-heading")}
            className={styles.section}
          >
            <h3 className={styles.heading}>
              {t.format("ui-points-add-heading")}
            </h3>
            <form
              className={styles.row}
              onSubmit={(event) => {
                event.preventDefault();
                const to = addSeries ?? series[0];
                if (
                  to === undefined ||
                  addX.trim() === "" ||
                  !Number.isFinite(addY) ||
                  busy.current
                ) {
                  return;
                }
                // A number only as the locale writes one; anything else ("0x10", a
                // label, a date) is text the app core reads.
                const x = parseX(addX, t.locale);
                correct(
                  { op: "add", series: to, x, y: addY },
                  t.format("ui-points-undo-add", { series: to }),
                  () => t.format("ui-points-added", { series: to }),
                );
                setAddX("");
                setAddY(Number.NaN);
              }}
            >
              <Select
                label={t.format("ui-points-add-series")}
                value={addSeries ?? series[0] ?? null}
                onChange={(key) => {
                  if (typeof key === "string") setAddSeries(key);
                }}
              >
                {series.map((name) => (
                  <Option key={name} id={name}>
                    {name}
                  </Option>
                ))}
              </Select>
              <TextField
                label={t.format("ui-points-add-x")}
                description={t.format("ui-points-add-x-hint")}
                value={addX}
                onChange={setAddX}
              />
              <NumberField
                label={t.format("ui-points-add-y")}
                value={addY}
                onChange={setAddY}
              />
              <Button type="submit">{t.format("ui-points-add")}</Button>
            </form>
          </section>
        </>
      )}
      <section
        aria-label={t.format("ui-points-file-heading")}
        className={styles.section}
      >
        <h3 className={styles.heading}>{t.format("ui-points-file-heading")}</h3>
        <form
          className={styles.row}
          onSubmit={(event) => {
            event.preventDefault();
            const path = exportPath.trim();
            if (path === "") return;
            exportTo(path, false);
          }}
        >
          <TextField
            label={t.format("ui-points-export-path")}
            description={t.format("ui-points-export-path-hint")}
            value={exportPath}
            onChange={setExportPath}
            spellCheck="false"
            autoComplete="off"
          />
          <Switch isSelected={notes} onChange={setNotes}>
            {t.format("ui-points-export-notes")}
          </Switch>
          <Switch isSelected={withImage} onChange={setWithImage}>
            {t.format("ui-points-export-image")}
          </Switch>
          <ModalDialog
            role="alertdialog"
            title={t.format("ui-export-exists", {
              name: replacing === null ? "" : fileName(replacing),
            })}
            isOpen={replacing !== null}
            onOpenChange={(open) => {
              if (!open) setReplacing(null);
            }}
          >
            {() => (
              <DialogActions>
                {/* The least destructive action takes the focus (APG Alert Dialog): Cancel
                    is the default, so Enter keeps the file. */}
                {/* eslint-disable-next-line jsx-a11y/no-autofocus -- see above */}
                <Button autoFocus onPress={keepFile}>
                  {t.format("ui-export-keep")}
                </Button>
                <Button
                  onPress={() => {
                    const path = replacing;
                    setReplacing(null);
                    if (path !== null) exportTo(path, true);
                  }}
                >
                  {t.format("ui-export-replace")}
                </Button>
              </DialogActions>
            )}
          </ModalDialog>
          <Button type="submit" isDisabled={exportPath.trim() === ""}>
            {t.format("ui-points-export")}
          </Button>
        </form>
        {editable && (
          <form
            className={styles.row}
            onSubmit={(event) => {
              event.preventDefault();
              const path = importPath.trim();
              if (path === "") return;
              client
                .call({
                  command: "corrections_import",
                  args: { dataset: dataset.id, path, confirm: false },
                })
                .then((reply) => {
                  setFailure(null);
                  setPreview(reply);
                  announcer.announce({
                    text: summaryText(reply),
                    assertive: false,
                  });
                })
                .catch((error: unknown) => {
                  setFailure(message(error));
                });
            }}
          >
            <TextField
              label={t.format("ui-points-import-path")}
              description={t.format("ui-points-import-path-hint")}
              value={importPath}
              onChange={(next) => {
                setImportPath(next);
                setPreview(null);
              }}
              spellCheck="false"
              autoComplete="off"
            />
            <Button type="submit" isDisabled={importPath.trim() === ""}>
              {t.format("ui-points-preview")}
            </Button>
          </form>
        )}
        {preview !== null && (
          <div className={styles.row}>
            <p className={styles.status}>{summaryText(preview)}</p>
            <Button
              isDisabled={preview.applies.length === 0}
              onPress={() => {
                if (busy.current) return;
                busy.current = true;
                client
                  .call({
                    command: "corrections_import",
                    args: {
                      dataset: dataset.id,
                      path: importPath.trim(),
                      confirm: true,
                    },
                  })
                  .then(async (reply) => {
                    await load();
                    setPreview(null);
                    setFailure(null);
                    announcer.announce({
                      text: t.format("ui-points-imported", {
                        applies: { number: reply.applies.length },
                      }),
                      assertive: false,
                    });
                  })
                  .catch((error: unknown) => {
                    setFailure(message(error));
                  })
                  .finally(() => {
                    busy.current = false;
                  });
              }}
            >
              {t.format("ui-points-import")}
            </Button>
            <Button
              onPress={() => {
                setPreview(null);
              }}
            >
              {t.format("ui-cancel")}
            </Button>
          </div>
        )}
      </section>
      {failure !== null && (
        <p key={failure.key} role="alert" className={styles.failure}>
          {failure.text}
        </p>
      )}
    </div>
  );

  function summaryText(reply: ImportPreview): string {
    return t.format("ui-points-preview-summary", {
      applies: { number: reply.applies.length },
      conflicts: { number: reply.conflicts.length },
      duplicates: { number: reply.duplicates.length },
    });
  }
}
