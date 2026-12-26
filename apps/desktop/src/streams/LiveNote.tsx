// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { useLocalizer } from "../i18n.ts";
import styles from "./streams.module.css";

/**
 * While a live stream is heard, says above the plot, the table and the points that they show
 * something else: after an alarm it is natural to look there, and no view shows the
 * stream's rows yet.
 */
export function LiveNote({
  live,
  name,
}: {
  readonly live: boolean;
  /** The data the view shows; `null` when none is open. */
  readonly name: string | null;
}) {
  const t = useLocalizer();
  if (!live) return null;
  return (
    <p className={styles.note}>
      {name === null
        ? t.format("ui-live-not-shown")
        : t.format("ui-live-other-data", { name })}
    </p>
  );
}
