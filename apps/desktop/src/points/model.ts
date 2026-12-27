// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { AnchorText, ChartPointInfo, CursorState } from "@sonarithm/ipc";
import type { DataRow, DataSort } from "@sonarithm/ui";
import type { Localizer } from "@sonarithm/i18n";

import { shownNumber } from "../number-text.ts";
import { classText } from "../table/paging.ts";

/** The extraction summary's code: a dataset that has one was read from a chart (10 §5). */
export const SUMMARY_CODE = "SNR-ENG-385";

/** The code the app core gives for a dataset that was not read from a chart. */
export const NOT_A_CHART = "SNR-APP-086";

/** The classes stated plainly (03 §4 rule 3): every other class is an estimate. */
const PLAIN = new Set(["exact", "vector", "user_edited"]);

/**
 * A point's mark on the overlay, from its provenance class as speech chooses its words, not
 * from whether it has a confidence (rule 7; the #517 review of C02-T11).
 */
export function markKind(provenance: string): "edited" | "exact" | "estimate" {
  if (provenance === "user_edited") return "edited";
  return PLAIN.has(provenance) ? "exact" : "estimate";
}

/**
 * A typed x: a number only when the whole text is one as `locale` writes it (digits, an
 * optional sign and its decimal separator); anything else, such as "0x10", a label or a
 * date, stays text for the app core to read.
 */
export function parseX(text: string, locale: string): number | string {
  const trimmed = text.trim();
  const decimal =
    new Intl.NumberFormat(locale)
      .formatToParts(1.5)
      .find((part) => part.type === "decimal")?.value ?? ".";
  const escaped = decimal.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const number = new RegExp(`^[+-]?\\d+(${escaped}\\d+)?$`);
  return number.test(trimmed) ? Number(trimmed.replace(decimal, ".")) : trimmed;
}

/**
 * The point the view is on, by its ID: rows are numbered anew when a point is deleted, added
 * or brought back, so a row number can come to mean another point (F-246).
 */
export interface Choice {
  /** `null` when the cursor is on no point of this chart. */
  readonly id: string | null;
  /** The cursor report it is as new as; `null` until the app core answers the move. */
  readonly seq: number | null;
}

/**
 * Whether the cursor was moved elsewhere after `choice` was made. `moved` is the last report
 * of a move. A choice the app core has not answered yet is the newest thing known.
 */
export function movedSince(
  choice: Choice | null,
  moved: CursorState | null,
): boolean {
  if (moved === null) return false;
  if (choice === null) return true;
  return choice.seq !== null && moved.seq > choice.seq;
}

/** The column IDs of the points table. */
export const COLUMNS = [
  "point",
  "series",
  "x",
  "y",
  "provenance",
  "lowest",
] as const;
export type Column = (typeof COLUMNS)[number];

/** A point's x for reading: a number formatted, or the label or date as it is. */
export function xText(t: Localizer, x: AnchorText): string {
  return typeof x === "number"
    ? t.format("common-number", {
        value: shownNumber(x, 6),
      })
    : x;
}

/** A point's value for reading, or "no value" for a gap. */
export function yText(t: Localizer, y: number | null): string {
  return y === null
    ? t.format("ui-table-no-value")
    : t.format("common-number", {
        value: shownNumber(y, 6),
      });
}

/** The table rows: one per point, keyed by its stable ID. */
export function pointRows(
  t: Localizer,
  points: readonly ChartPointInfo[],
): DataRow[] {
  return points.map((p) => ({
    id: p.id,
    cells: {
      point: p.id,
      series: p.series,
      x: xText(t, p.x),
      y: yText(t, p.y),
      // In the words speech uses, with the confidence (03 §4 rule 3, AGENTS rule 7).
      provenance: classText(t, p.provenance, p.confidence),
      lowest: t.format(p.lowest ? "ui-table-yes" : "ui-table-no"),
    },
  }));
}

/** The value a column sorts by: numbers as numbers, gaps and missing confidences last. */
function sortValue(p: ChartPointInfo, column: string): number | string {
  switch (column) {
    case "y":
      return p.y ?? Number.POSITIVE_INFINITY;
    case "provenance":
      // By confidence: the lowest first ascending, so the least certain points come first.
      return p.confidence ?? Number.POSITIVE_INFINITY;
    case "x":
      return p.x;
    case "series":
      return p.series;
    case "lowest":
      return p.lowest ? 0 : 1;
    default:
      return p.row;
  }
}

/** The points in `sort`'s order, stable on the table order (the row). */
export function sortPoints(
  points: readonly ChartPointInfo[],
  sort: DataSort | null,
): ChartPointInfo[] {
  const out = [...points];
  if (sort === null) return out;
  const sign = sort.direction === "descending" ? -1 : 1;
  out.sort((a, b) => {
    const va = sortValue(a, sort.column);
    const vb = sortValue(b, sort.column);
    const order =
      typeof va === "number" && typeof vb === "number"
        ? va - vb
        : String(va).localeCompare(String(vb));
    return order === 0 ? a.row - b.row : sign * order;
  });
  return out;
}

/**
 * The next point in a lowest-confidence stretch after the point at table row `from`, in
 * table order, wrapping to the first; `null` when no series has a stretch (C02-T11). The
 * stretch is the one the app core marks with the rule announcements use (C02-T09, OD-07).
 */
export function nextLowest(
  points: readonly ChartPointInfo[],
  from: number | null,
): ChartPointInfo | null {
  const lowest = points.filter((p) => p.lowest);
  if (lowest.length === 0) return null;
  const after = lowest.find((p) => from === null || p.row > from);
  return after ?? lowest[0] ?? null;
}
