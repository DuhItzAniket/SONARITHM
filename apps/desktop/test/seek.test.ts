// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Scrubbing without a drag (B06-T06; A11Y-26): 5-second steps and a typed time, inside
// the Score, or inside the band behind the newest data while live.
import assert from "node:assert/strict";
import { test } from "node:test";

import type { TransportState } from "@sonarithm/ipc";

import {
  decimalSeparator,
  parseTime,
  seekRange,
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
    output: null,
    live: liveBand !== null,
    liveBand,
    liveStream: liveBand === null ? null : "s1",
    liveWaiting: false,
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

test("b06_t06_the_locale_decimal_separator_is_accepted", () => {
  assert.equal(decimalSeparator("de-DE"), ",");
  assert.equal(decimalSeparator("en-US"), ".");
  assert.equal(parseTime("12,5", ","), 12.5);
  assert.equal(parseTime("1:15,5", ","), 75.5);
  assert.equal(parseTime("12.5", ","), 12.5, "the point still works");
  assert.equal(parseTime("1,5"), null, "not in a point locale");
});

test("b06_t06_live_seeks_stay_in_the_band_the_app_core_reports", () => {
  // TransportState.liveBand: the band behind the newest data the playhead is kept in.
  const band = { startS: 96, endS: 99.5 };
  assert.deepEqual(seekRange(state(98, 100, band)), { min: 96, max: 99.5 });
  // Not live: the whole Score.
  assert.deepEqual(seekRange(state(98, 100)), { min: 0, max: 100 });
});

test("b06_t06_the_range_shown_is_rounded_inwards_so_it_is_accepted", () => {
  const band = { startS: 96.03, endS: 99.47 };
  assert.deepEqual(seekRange(state(98, 100, band)), { min: 96.1, max: 99.4 });
  assert.deepEqual(seekRange(state(0, 0.3)), { min: 0, max: 0.3 });
  // Narrower than a tenth: the exact ends.
  const narrow = { startS: 1.01, endS: 1.04 };
  assert.deepEqual(seekRange(state(1, 2, narrow)), { min: 1.01, max: 1.04 });
});
