// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// What a scale costs, in the words a listener gets before reading values from it (C04-T09).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";

import type { Scales } from "../src/inspector/cost-text.ts";
import { costText } from "../src/inspector/cost-text.ts";

const t = createLocalizer(
  SOURCE_LOCALE,
  ["ui", "units"].map((name) =>
    readFileSync(
      new URL(
        `../../../crates/sonarithm-i18n/locales/en-US/${name}.ftl`,
        import.meta.url,
      ),
      "utf8",
    ),
  ),
);
/** Isolation marks around arguments are for the eye's layout, not words. */
const words = (scales: Scales | null) =>
  costText(t, scales)?.replaceAll(/[\u2068\u2069]/g, "");

const reply = (current: Scales["current"]): Scales => ({
  reply: "music_scales",
  lowHz: 400.00000000000006,
  highHz: 1400,
  scales: [],
  current,
});

test("sdr_10_the_cost_of_a_scale_is_said_in_words", () => {
  assert.equal(
    words(
      reply({
        name: "C major pentatonic",
        pitches: 9,
        largestShiftCents: 165.004,
        sameWithin: 0.1452,
      }),
    ),
    "9 different pitches between 400 and 1,400 hertz. Values can sound the same if they lie closer together than 15 percent of the range. Each pitch moves by up to 165 cents.",
  );
});

test("sdr_10_a_share_that_does_not_hold_everywhere_is_left_out", () => {
  assert.equal(
    words(
      reply({
        name: "C chromatic",
        pitches: 1,
        largestShiftCents: 65,
        sameWithin: null,
      }),
    ),
    "1 pitch between 400 and 1,400 hertz. Each pitch moves by up to 65 cents.",
  );
  assert.equal(
    words(
      reply({
        name: "C chromatic",
        pitches: 0,
        largestShiftCents: 0,
        sameWithin: null,
      }),
    ),
    "No pitch of this scale lies between 400 and 1,400 hertz, so nothing changes.",
  );
  assert.equal(words(null), undefined);
  assert.equal(words(reply(null)), undefined);
});
