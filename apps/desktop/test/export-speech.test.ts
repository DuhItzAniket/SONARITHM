// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The export result sentence (B05-T05; T-11, A11Y-24): a snapshot of what is said.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";

import {
  doneSpeech,
  durationText,
  resultSpeech,
} from "../src/export/speech.ts";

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
  diagnostics: [],
};

const warning = (message: string) => ({
  severity: "warning",
  code: "SNR-ENG-525",
  rules: [],
  message,
  pointer: null,
});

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

test("c04_t11 a render's warnings are said after the result: one in full, of more the first", () => {
  const result = resultSpeech(t, RESULT);
  assert.equal(doneSpeech(t, RESULT), result);
  const said = (...messages: string[]) =>
    doneSpeech(t, { ...RESULT, diagnostics: messages.map(warning) });
  assert.equal(
    said("Track `line` can fall silent."),
    `${result} Warning: Track \`line\` can fall silent.`,
  );
  assert.equal(
    said("First.", "Second."),
    `${result} Warning: First. 1 more warning is listed in the dialog.`,
  );
  assert.equal(
    said("First.", "Second.", "Third."),
    `${result} Warning: First. 2 more warnings are listed in the dialog.`,
  );
});

test("durations are said in words", () => {
  assert.equal(durationText(t, 1), "1 second");
  assert.equal(durationText(t, 60), "1 minute 0 seconds");
  assert.equal(durationText(t, 125), "2 minutes 5 seconds");
});
