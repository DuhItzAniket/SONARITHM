// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { NavQuery } from "@sonarithm/ipc";

/**
 * The statistics of the query menu's Statistics section (keyboard §7, C05-T06), in menu
 * order, as `nav_query`'s `query` tags. ECHOMETRIC computes them from the table, and the
 * app core words the answer, why there is none included ("Not meaningful for continuous
 * values").
 *
 * The contract is approved (2026-12-06), but CURVASONA's IPC half is not integrated yet, so
 * the generated `NavQuery` does not have these tags. Until it does, the menu types them
 * here and widens `NavQuery` with them. When the generated union has them, `MenuQuery` is
 * `NavQuery` and this widening goes. Generated files are never edited by hand.
 */
export const STATISTICS = [
  "mean",
  "median",
  "mode",
  "standardDeviation",
  "sum",
  "count",
] as const;

export type Statistic = (typeof STATISTICS)[number];

/** A question the menu asks: the generated ones, and the statistics. */
export type MenuQuery = NavQuery | { readonly query: Statistic };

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
