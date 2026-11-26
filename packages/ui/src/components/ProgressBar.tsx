// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { ProgressBar as AriaProgressBar } from "react-aria-components";

import { cx } from "./cx.ts";
import styles from "./progress.module.css";

/** Props for {@link ProgressBar}. */
export interface ProgressBarProps {
  /** What is in progress, such as "Exporting temps.wav". */
  readonly label: string;
  /** Done so far, 0 to 100. */
  readonly value: number;
  /** The value in words, such as "40 %"; shown beside the bar and read as its value text. */
  readonly valueText: string;
}

/**
 * A progress bar (APG `progressbar`, design-language §11) for a job such as an export. The
 * value shows as text beside the bar, so it never rests on the bar's length or colour
 * (DL-X08). It is not a live region: a screen reader reads it on demand (A11Y-17), and the
 * job's start and end are announced by the feature, once each.
 */
export function ProgressBar({ label, value, valueText }: ProgressBarProps) {
  return (
    <AriaProgressBar
      className={cx(styles.progress)}
      value={value}
      valueLabel={valueText}
      aria-label={label}
    >
      {({ percentage }) => (
        <>
          <div className={cx(styles.header)}>
            <span className={cx(styles.label)}>{label}</span>
            <span className={cx(styles.value)}>{valueText}</span>
          </div>
          <div className={cx(styles.track)}>
            <div
              className={cx(styles.fill)}
              style={{ inlineSize: `${String(percentage ?? 0)}%` }}
            />
          </div>
        </>
      )}
    </AriaProgressBar>
  );
}
