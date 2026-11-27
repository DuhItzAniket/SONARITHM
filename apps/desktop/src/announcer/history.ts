// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/** The most announcements the log keeps in the UI; the app core keeps the full history. */
export const LOG_LIMIT = 200;

/**
 * One line of the announcement history (A11Y-24; keyboard §9.1): an app-core announcement
 * or one the UI made itself, as shown (unit symbols).
 */
export interface HistoryEntry {
  /** Unique within the history: `core-<seq>` for the app core's, `ui-<n>` for the UI's. */
  readonly id: string;
  /** The text shown and sent to braille. */
  readonly display: string;
  /**
   * The live kind of an announcement that updates on every keystroke (the palette's
   * result count, the plot's shown range, the table's window). Consecutive entries of the
   * same live kind replace each other, so the history keeps the one last heard instead
   * of one per keystroke (keyboard §9.1).
   */
  readonly live?: string;
}

/**
 * The history with `entry` added: it replaces the last entry when both are of the same
 * live kind, and otherwise is appended, keeping at most {@link LOG_LIMIT} entries.
 */
export function append(
  entries: readonly HistoryEntry[],
  entry: HistoryEntry,
): readonly HistoryEntry[] {
  const last = entries.at(-1);
  if (entry.live !== undefined && last?.live === entry.live) {
    return [...entries.slice(0, -1), entry];
  }
  return [...entries.slice(1 - LOG_LIMIT), entry];
}
