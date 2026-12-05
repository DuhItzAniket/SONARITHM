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
  NumberField,
  Option,
  PointOverlay,
  Select,
  Switch,
  TextField,
} from "@sonarithm/ui";
import type { FocusEvent } from "react";
import { useCallback, useEffect, useRef, useState } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useLocalizer } from "../i18n.ts";
import styles from "./points.module.css";
import type { Column } from "./model.ts";
import {
  COLUMNS,
  nextLowest,
  pointRows,
  sortPoints,
  xText,
  yText,
} from "./model.ts";

/** The most points the view loads (the app core sends at most 2 000 per page). */
const MAX_POINTS = 10_000;
const PAGE = 2_000;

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
 * - **The selected point** (the cursor's) can be given a new value or deleted, and a point
 *   added to a series. Each change is one undoable correction, and the corrected point is
 *   said from the new reading, "Rain#4: 64, edited".
 * - **The correction file** exports and imports, with a preview of what an import does.
 */
export function PointsView({
  client,
  dataset,
  announcer,
  cursor,
  nextLowestRequest,
}: {
  readonly client: Client;
  readonly dataset: DatasetSummary;
  readonly announcer: Announcer;
  /** The one cursor, as Rust last reported it. */
  readonly cursor: CursorState | null;
  /** Changes when "Next point of lowest confidence" runs; 0 at first. */
  readonly nextLowestRequest: number;
}) {
  const t = useLocalizer();
  const [points, setPoints] = useState<readonly ChartPointInfo[] | null>(null);
  const [total, setTotal] = useState(0);
  const [image, setImage] = useState<ChartImageInfo | null>(null);
  const [editable, setEditable] = useState(false);
  const [notChart, setNotChart] = useState(false);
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
  const [importPath, setImportPath] = useState("");
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const container = useRef<HTMLDivElement>(null);
  const sentRow = useRef<number | null>(null);
  const loadId = useRef(0);

  const message = (error: unknown) =>
    error instanceof Error ? error.message : String(error);

  // Every point, page by page (at most MAX_POINTS); a newer load replaces an older one.
  const load = useCallback(async (): Promise<readonly ChartPointInfo[]> => {
    const id = ++loadId.current;
    const all: ChartPointInfo[] = [];
    let offset = 0;
    for (;;) {
      const page = await client.call({
        command: "chart_points",
        args: { dataset: dataset.id, offset, limit: PAGE },
      });
      if (id !== loadId.current) return all;
      if (offset === 0) {
        setImage(page.image);
        setEditable(page.editable);
        setTotal(page.total);
      }
      all.push(...page.points);
      offset += page.points.length;
      if (
        page.points.length === 0 ||
        offset >= page.total ||
        offset >= MAX_POINTS
      ) {
        break;
      }
    }
    setPoints(all);
    return all;
  }, [client, dataset.id]);

  useEffect(() => {
    setPoints(null);
    setNotChart(false);
    load().catch((error: unknown) => {
      if (error instanceof IpcFailure) setNotChart(true);
      else setFailure(message(error));
    });
  }, [load, setFailure]);

  const cursorRow =
    cursor !== null && cursor.dataset === dataset.id ? cursor.row : null;
  const selected =
    points?.find((p) => cursorRow !== null && p.row === cursorRow) ?? null;

  const moveCursor = useCallback(
    (row: number, origin: CursorOrigin) => {
      sentRow.current = row;
      void client
        .call({
          command: "cursor_set",
          args: { dataset: dataset.id, row, origin },
        })
        .catch(() => undefined);
    },
    [client, dataset.id],
  );

  // "Next point of lowest confidence": the next point in a stretch after the cursor.
  const lastRequest = useRef(nextLowestRequest);
  useEffect(() => {
    if (nextLowestRequest === lastRequest.current || points === null) return;
    lastRequest.current = nextLowestRequest;
    const next = nextLowest(points, cursorRow);
    if (next === null) {
      announcer.announce({
        text: t.format("ui-points-no-lowest"),
        assertive: false,
      });
      return;
    }
    // Said by the app core, as a move on the plot is.
    moveCursor(next.row, "plot");
  }, [nextLowestRequest, points, cursorRow, moveCursor, announcer, t]);

  // The focused row is the cursor: its cue plays, and the screen reader reads the row.
  const onFocus = (event: FocusEvent<HTMLDivElement>) => {
    const row = (event.target as Element).closest<HTMLElement>("[data-key]");
    const id = row?.dataset.key;
    const point = points?.find((p) => p.id === id);
    if (point !== undefined && point.row !== sentRow.current) {
      moveCursor(point.row, "table");
    }
  };

  const pointName = (edit: PointEdit) =>
    edit.op === "add" ? edit.series : edit.point;

  /**
   * Applies one correction, reads the points again and says what changed: the corrected
   * point from the new reading, or, when the edit did not apply (`SNR-ENG-386`), why.
   */
  const correct = (
    edit: PointEdit,
    said: (after: readonly ChartPointInfo[]) => string,
  ) => {
    if (busy) return;
    setBusy(true);
    client
      .call({
        command: "chart_point_edit",
        args: { dataset: dataset.id, edit, label: null },
      })
      .then(async (state: CorrectionsState) => {
        const after = await load();
        setFailure(null);
        // The edit just made is the document's last; it may not have applied.
        const document = JSON.parse(state.text) as {
          readonly edits?: readonly { readonly id?: string }[];
        };
        const newest = document.edits?.at(-1)?.id;
        if (newest !== undefined && state.notApplied.includes(newest)) {
          setFailure(
            t.format("ui-points-not-applied", { point: pointName(edit) }),
          );
        } else {
          announcer.announce({ text: said(after), assertive: false });
        }
      })
      .catch((error: unknown) => {
        setFailure(message(error));
      })
      .finally(() => {
        setBusy(false);
      });
  };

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
  const overlay: OverlayPoint[] = points.flatMap((p) =>
    p.at === null
      ? []
      : [
          {
            id: p.id,
            at: [p.at[0], p.at[1]] as const,
            kind:
              p.provenance === "user_edited"
                ? ("edited" as const)
                : p.confidence !== null
                  ? ("estimate" as const)
                  : ("exact" as const),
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
            if (point !== undefined) moveCursor(point.row, "plot");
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
      <div onFocus={onFocus}>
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
          onSortChange={setSort}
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
            {selected === null ? (
              <p className={styles.status}>
                {t.format("ui-points-none-selected")}
              </p>
            ) : (
              <form
                className={styles.row}
                onSubmit={(event) => {
                  event.preventDefault();
                  if (!Number.isFinite(newValue)) return;
                  const y = newValue;
                  const id = selected.id;
                  correct({ op: "move", point: id, y }, (after) => {
                    const now = after.find((p) => p.id === id);
                    return t.format("ui-points-edited", {
                      point: id,
                      value: yText(t, now?.y ?? y),
                    });
                  });
                  setNewValue(Number.NaN);
                }}
              >
                <p className={styles.current}>
                  {`${selected.id}: ${xText(t, selected.x)}, ${yText(t, selected.y)}`}
                </p>
                <NumberField
                  label={t.format("ui-points-new-value")}
                  value={newValue}
                  onChange={setNewValue}
                />
                <Button
                  type="submit"
                  isDisabled={busy || !Number.isFinite(newValue)}
                >
                  {t.format("ui-points-correct")}
                </Button>
                <Button
                  isDisabled={busy}
                  onPress={() => {
                    const id = selected.id;
                    correct({ op: "delete", point: id }, () =>
                      t.format("ui-points-deleted", { point: id }),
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
                  !Number.isFinite(addY)
                ) {
                  return;
                }
                const x = Number.isFinite(Number(addX))
                  ? Number(addX)
                  : addX.trim();
                correct({ op: "add", series: to, x, y: addY }, () =>
                  t.format("ui-points-added", { series: to }),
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
              <Button
                type="submit"
                isDisabled={
                  busy || addX.trim() === "" || !Number.isFinite(addY)
                }
              >
                {t.format("ui-points-add")}
              </Button>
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
            client
              .call({
                command: "corrections_export",
                args: {
                  dataset: dataset.id,
                  path,
                  notes,
                  includeImage: withImage,
                },
              })
              .then(() => {
                setFailure(null);
                announcer.announce({
                  text: t.format("ui-points-exported", {
                    name: fileName(path),
                  }),
                  assertive: false,
                });
              })
              .catch((error: unknown) => {
                setFailure(message(error));
              });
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
              isDisabled={busy || preview.applies.length === 0}
              onPress={() => {
                setBusy(true);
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
                    setBusy(false);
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
