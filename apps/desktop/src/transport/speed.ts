// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * The playback speeds the UI offers, within the 0.25 to 4 the app core accepts (FR-050). The
 * steps are a proposal; 1, the Score as compiled, stays the default. A speed changes when
 * things sound, not their pitch, except for audified data, which is read faster or slower as
 * a recording is (06 §5).
 */
export const SPEEDS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4] as const;

/** The next faster (`1`) or slower (`-1`) step from `speed`; `null` at the last one. */
export function speedStep(speed: number, direction: 1 | -1): number | null {
  const steps = direction === 1 ? SPEEDS : [...SPEEDS].reverse();
  return steps.find((step) => (step - speed) * direction > 1e-9) ?? null;
}
