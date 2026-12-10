// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Ref } from "react";
import { useCallback } from "react";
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
  /**
   * Whether a script may focus the bar (`tabindex="-1"`, never in the Tab order): a feature
   * moves the focus here when the button that started the job goes away, so the focus is
   * never lost and a screen reader reads the progress.
   */
  readonly focusable?: boolean;
  /** The bar's element, to focus it. */
  readonly ref?: Ref<HTMLDivElement>;
}

/**
 * A progress bar (APG `progressbar`, design-language §11) for a job such as an export. The
 * value shows as text beside the bar, so it never rests on the bar's length or colour
 * (DL-X08). It is not a live region: a screen reader reads it on demand (A11Y-17), and the
 * job's start and end are announced by the feature, once each.
 */
export function ProgressBar({
  label,
  value,
  valueText,
  focusable = false,
  ref,
}: ProgressBarProps) {
  // React Aria's progress bar passes no tabIndex through, so set it on the element.
  const element = useCallback(
    (node: HTMLDivElement | null) => {
      if (node !== null) {
        if (focusable) node.tabIndex = -1;
        else node.removeAttribute("tabindex");
      }
      if (typeof ref === "function") ref(node);
      else if (ref != null) ref.current = node;
    },
    [focusable, ref],
  );
  return (
    <AriaProgressBar
      ref={element}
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
