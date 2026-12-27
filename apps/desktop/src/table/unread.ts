// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import { IpcFailure } from "@sonarithm/ipc";

/**
 * Why rows could not be read, in plain words, by the app core's error code. Its own message
 * is never shown: it is written for whoever writes specs (dataset IDs, transforms, sections
 * of the documentation), and one from the system could hold a path (AGENTS rule 9).
 */
const REASONS = new Map([
  ["SNR-APP-002", "ui-table-unread-closed"],
  ["SNR-DATA-041", "ui-table-unread-provenance"],
  ["SNR-DATA-050", "ui-table-unread-column"],
  ["SNR-DATA-051", "ui-table-unread-column"],
] as const);

function withReason(t: Localizer, text: string, error: unknown): string {
  const reason =
    error instanceof IpcFailure
      ? new Map<string, string>(REASONS).get(error.code)
      : undefined;
  return reason === undefined ? text : `${text} ${t.format(reason)}`;
}

/** What is said when a table could not be searched. Only a closed dataset has a reason here. */
export function unsearched(t: Localizer, error: unknown): string {
  const closed = error instanceof IpcFailure && error.code === "SNR-APP-002";
  const text = t.format("ui-find-failed");
  return closed ? `${text} ${t.format("ui-table-unread-closed")}` : text;
}

/** What is shown and said when a table has no rows to show because none could be read. */
export function tableUnread(t: Localizer, error: unknown): string {
  return withReason(t, t.format("ui-table-unread"), error);
}

/**
 * What is said when the rows `from` to `to` (1-based) could not be read. `row` is the row
 * the person is on, `null` when they are on none (a column header, another region).
 */
export function rowsUnread(
  t: Localizer,
  from: number,
  to: number,
  row: number | null,
  error: unknown,
): string {
  const range = { from: { number: from }, to: { number: to } };
  return withReason(
    t,
    row === null
      ? t.format("ui-table-rows-unread", range)
      : t.format("ui-table-rows-unread-on-row", {
          ...range,
          row: { number: row },
        }),
    error,
  );
}
