// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { useLocalizer } from "../i18n.ts";
import styles from "./announcer.module.css";
import type { HistoryEntry } from "./history.ts";

/**
 * The announcement history: the text record of everything spoken (A11Y-24), with display
 * text (unit symbols). It is a `log`, but not a live one: the announcer already spoke each
 * entry, and a second live region would say it twice. It holds the app core's
 * announcements and the UI's own; an announcement that updates on every keystroke keeps
 * one entry, the one last heard (keyboard §9.1).
 */
export function AnnouncementLog({
  entries,
}: {
  readonly entries: readonly HistoryEntry[];
}) {
  const t = useLocalizer();
  return (
    <div
      role="log"
      aria-live="off"
      aria-label={t.format("ui-tab-announcements")}
    >
      {entries.length === 0 ? (
        <p className={styles.empty}>{t.format("ui-no-announcements")}</p>
      ) : (
        <ol className={styles.log}>
          {entries.map((entry) => (
            <li key={entry.id} className={styles.entry}>
              {entry.display}
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}
