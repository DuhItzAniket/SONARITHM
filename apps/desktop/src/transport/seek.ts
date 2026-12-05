// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { TransportState } from "@sonarithm/ipc";

/**
 * The step of Back and Forward (keyboard §5.3, B06-T06). They send it as a relative seek
 * (`transport_seek_by`), so the app core moves from where the playhead really is, not from
 * the last state the UI saw (B06-T06 review).
 */
export const SEEK_STEP_S = 5;

/**
 * The range Go to time offers: the whole Score, or while live the band behind the newest
 * data that the app core keeps the playhead in (`TransportState.liveBand`; ADR-0017). It is
 * rounded inwards to a tenth of a second, so the bounds shown are times that are accepted;
 * the app core clamps the seek to the exact range in any case.
 */
export function seekRange(state: TransportState): {
  readonly min: number;
  readonly max: number;
} {
  const band = state.liveBand;
  const exact =
    state.live && band !== null
      ? { min: band.startS, max: band.endS }
      : { min: 0, max: state.durationS };
  // The nudge keeps a float such as 0.30000000000000004 from rounding a whole tenth away;
  // adding 0 turns the -0 that `ceil` gives at the start into 0, so "-0" is never shown.
  const min = Math.ceil(exact.min * 10 - 1e-9) / 10 + 0;
  const max = Math.floor(exact.max * 10 + 1e-9) / 10;
  // A range narrower than a tenth keeps its exact ends.
  return min <= max ? { min, max } : exact;
}

/** The decimal separator of `locale`, such as "," in "de-DE". */
export function decimalSeparator(locale: string): string {
  return (
    new Intl.NumberFormat(locale)
      .formatToParts(1.5)
      .find((part) => part.type === "decimal")?.value ?? "."
  );
}

/**
 * A typed time in seconds: a number of seconds ("75", "12.5") or minutes and seconds
 * ("1:15", "1:15.5"), with "." or the locale's decimal separator (`decimal`). `null` when
 * it is neither.
 */
export function parseTime(text: string, decimal = "."): number | null {
  let typed = text.trim();
  if (decimal !== "." && decimal !== ":") typed = typed.replace(decimal, ".");
  const seconds = /^(\d+(?:\.\d+)?)$/.exec(typed);
  if (seconds !== null) return Number(seconds[1]);
  const minutes = /^(\d+):([0-5]?\d(?:\.\d+)?)$/.exec(typed);
  if (minutes !== null) return Number(minutes[1]) * 60 + Number(minutes[2]);
  return null;
}
