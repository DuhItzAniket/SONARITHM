// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { NavQuery } from "@sonarithm/ipc";

/**
 * The statistics of the query menu's Statistics section (keyboard §7, C05-T06), in menu
 * order, as `nav_query`'s `query` tags. ECHOMETRIC computes them from the table, and the
 * app core words the answer, why there is none included ("Not meaningful for continuous
 * values").
 */
export const STATISTICS = [
  "mean",
  "median",
  "mode",
  "standardDeviation",
  "sum",
  "count",
] as const satisfies readonly NavQuery["query"][];

export type Statistic = (typeof STATISTICS)[number];

/** The menu keys that are questions with no argument, so the key is the whole question. */
export const PLAIN_QUERIES: ReadonlySet<string> = new Set([
  "summary",
  "minimum",
  "maximum",
  "range",
  ...STATISTICS,
]);

/** The `ui-query-*` message of a statistic: `standardDeviation` → `standard-deviation`. */
export function statisticMessage(statistic: Statistic): string {
  return `ui-query-${statistic.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`;
}
