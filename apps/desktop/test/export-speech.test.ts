// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The export result sentence (B05-T05; T-11, A11Y-24): a snapshot of what is said.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";

import { durationText, resultSpeech } from "../src/export/speech.ts";

const dir = new URL(
  "../../../crates/sonarithm-i18n/locales/en-US/",
  import.meta.url,
);
const t = createLocalizer(
  SOURCE_LOCALE,
  readdirSync(dir)
    .filter((name) => name.endsWith(".ftl"))
    .sort()
    .map((name) => readFileSync(new URL(name, dir), "utf8")),
);

const RESULT = {
  audio: "temps.flac",
  manifest: "temps.render.json",
  cues: "temps.cues.vtt",
  durationS: 91.2,
  sampleRate: 48000,
  integratedLufs: -16.1,
  truePeakDbtp: -1.2,
};

test("t_11 the export result says length, sample rate, loudness and cues (snapshot)", () => {
  assert.equal(
    resultSpeech(t, RESULT),
    "Exported temps.flac: 1 minute 31 seconds, 48 kilohertz, -16.1 LUFS. Cues in temps.cues.vtt.",
  );
  assert.equal(
    resultSpeech(t, {
      ...RESULT,
      cues: null,
      integratedLufs: null,
      sampleRate: 44100,
      durationS: 4,
    }),
    "Exported temps.flac: 4 seconds, 44.1 kilohertz, silent.",
  );
});

test("durations are said in words", () => {
  assert.equal(durationText(t, 1), "1 second");
  assert.equal(durationText(t, 60), "1 minute 0 seconds");
  assert.equal(durationText(t, 125), "2 minutes 5 seconds");
});
