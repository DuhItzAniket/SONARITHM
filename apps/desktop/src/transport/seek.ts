// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { TransportState } from "@sonarithm/ipc";

/** The step of Back and Forward (keyboard §5.3, B06-T06). */
export const SEEK_STEP_S = 5;

/**
 * The live lag of `sonarithm-app`'s `live.rs` (`LAG`, 2 s): while live, the app core keeps
 * the playhead from 2 × LAG to LAG / 4 behind the newest data and moves it back from
 * anywhere else. Mirrored here so a seek stays where it is sent; the two must change
 * together.
 */
export const LIVE_LAG_S = 2;

/** Where a seek may go: the whole Score, or the band behind the newest data when live. */
export function seekRange(state: TransportState): {
  readonly min: number;
  readonly max: number;
} {
  const end = state.durationS;
  if (!state.live) return { min: 0, max: end };
  return {
    min: Math.max(0, end - 2 * LIVE_LAG_S),
    max: Math.max(0, end - LIVE_LAG_S / 4),
  };
}

/** `seconds` inside the range. */
export function clampSeek(state: TransportState, seconds: number): number {
  const { min, max } = seekRange(state);
  return Math.min(max, Math.max(min, seconds));
}

/** The target of Back (`-1`) or Forward (`1`) from the current position. */
export function stepTarget(state: TransportState, direction: -1 | 1): number {
  return clampSeek(state, state.positionS + direction * SEEK_STEP_S);
}

/**
 * A typed time in seconds: a number of seconds ("75", "12.5") or minutes and seconds
 * ("1:15", "1:15.5"). `null` when it is neither.
 */
export function parseTime(text: string): number | null {
  const typed = text.trim();
  const seconds = /^(\d+(?:\.\d+)?)$/.exec(typed);
  if (seconds !== null) return Number(seconds[1]);
  const minutes = /^(\d+):([0-5]?\d(?:\.\d+)?)$/.exec(typed);
  if (minutes !== null) return Number(minutes[1]) * 60 + Number(minutes[2]);
  return null;
}
