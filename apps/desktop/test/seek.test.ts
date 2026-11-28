// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Scrubbing without a drag (B06-T06; A11Y-26): 5-second steps and a typed time, inside
// the Score, or inside the band behind the newest data while live.
import assert from "node:assert/strict";
import { test } from "node:test";

import type { TransportState } from "@sonarithm/ipc";

import {
  clampSeek,
  parseTime,
  seekRange,
  stepTarget,
} from "../src/transport/seek.ts";

const state = (
  positionS: number,
  durationS: number,
  liveBand: { startS: number; endS: number } | null = null,
) =>
  ({
    status: "paused",
    positionS,
    durationS,
    speed: 1,
    loopRange: null,
    loaded: true,
    device: null,
    live: liveBand !== null,
    liveBand,
    xruns: 0,
    muted: false,
    excludedTracks: [],
  }) as TransportState;

test("a11y_26_typed_times_read_as_seconds_or_minutes_and_seconds", () => {
  assert.equal(parseTime("75"), 75);
  assert.equal(parseTime(" 12.5 "), 12.5);
  assert.equal(parseTime("1:15"), 75);
  assert.equal(parseTime("2:05.5"), 125.5);
  for (const bad of ["", "abc", "1:75", "-3", "1:2:3", "1,5"]) {
    assert.equal(parseTime(bad), null, bad);
  }
});

test("a11y_26_steps_stay_inside_the_score", () => {
  assert.equal(stepTarget(state(12, 60), 1), 17);
  assert.equal(stepTarget(state(12, 60), -1), 7);
  assert.equal(stepTarget(state(3, 60), -1), 0);
  assert.equal(stepTarget(state(58, 60), 1), 60);
});

test("b06_t06_live_seeks_stay_in_the_band_the_app_core_reports", () => {
  // TransportState.liveBand: the band behind the newest data the playhead is kept in.
  const band = { startS: 96, endS: 99.5 };
  assert.deepEqual(seekRange(state(98, 100, band)), { min: 96, max: 99.5 });
  assert.equal(clampSeek(state(98, 100, band), 10), 96);
  assert.equal(stepTarget(state(98, 100, band), 1), 99.5);
  // Not live: the whole Score.
  assert.deepEqual(seekRange(state(98, 100)), { min: 0, max: 100 });
});
