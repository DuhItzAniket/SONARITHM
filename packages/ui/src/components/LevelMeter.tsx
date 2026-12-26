// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { useEffect, useRef } from "react";
import { Meter } from "react-aria-components";

import { SeverityIcon } from "../icons/Severity.tsx";
import { cx } from "./cx.ts";
import styles from "./level.module.css";

/** Props for {@link LevelMeter}. */
export interface LevelMeterProps {
  /** What is measured, such as "Output level". */
  readonly label: string;
  readonly minValue: number;
  readonly maxValue: number;
  /** The level, or `minValue` while there is none. */
  readonly value: number;
  /**
   * The reading and the mark in words, such as "−14 decibels, limited earlier"; what a
   * screen reader reads. Never empty: React Aria would write a percentage instead.
   */
  readonly valueText: string;
  /** The reading as shown, such as "−14 dB" or "Not playing". */
  readonly reading: string;
  /** A warning beside the reading, such as "Limiting", or `null`. */
  readonly mark: string | null;
  /**
   * Moves the bar without rendering: called once with a function that takes how full the bar
   * is, 0 to 1, and returns what stops it. Without it the bar shows `value`.
   */
  readonly follow?: (draw: (fraction: number) => void) => () => void;
}

/**
 * A level meter (APG `meter`, design-language §11): a label, a bar, the reading and a place
 * for a warning. All of it is in words too, so nothing rests on the bar or on colour
 * (DL-X08). Each part keeps its place whatever it says, so nothing around it moves.
 *
 * It is not a control and not a live region: a screen reader reads it on demand (A11Y-17).
 * Chromium shows Windows a meter as a progress bar, and NVDA beeps at each new percentage of
 * one. The value text is in words, which is no percentage. [CHECK with NVDA.]
 */
export function LevelMeter({
  label,
  minValue,
  maxValue,
  value,
  valueText,
  reading,
  mark,
  follow,
}: LevelMeterProps) {
  const fill = useRef<HTMLDivElement>(null);
  const draw = (fraction: number) => {
    if (fill.current !== null) {
      fill.current.style.transform = `scaleX(${fraction.toFixed(4)})`;
    }
  };
  const still = (value - minValue) / (maxValue - minValue);
  useEffect(() => {
    if (follow === undefined) draw(still);
  }, [follow, still]);
  useEffect(() => follow?.(draw), [follow]);
  return (
    <Meter
      className={cx(styles.meter)}
      aria-label={label}
      minValue={minValue}
      maxValue={maxValue}
      value={value}
      valueLabel={valueText}
    >
      <span className={cx(styles.label)}>{label}</span>
      <span className={cx(styles.track)}>
        <div ref={fill} className={cx(styles.fill)} data-level-fill="" />
      </span>
      <span className={cx(styles.reading)}>{reading}</span>
      <span className={cx(styles.mark)}>
        {mark !== null && (
          <>
            <SeverityIcon severity="warning" />
            {mark}
          </>
        )}
      </span>
    </Meter>
  );
}
