// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// What is said of a sound that would last too long (F-324): each place names what can be done
// there. The spec editor has the pace; "Choose what to hear" has not.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";
import type { CompileReport, DiagnosticInfo } from "@sonarithm/ipc";
import { connect, createMockTransport } from "@sonarithm/ipc";

import { tooLongText } from "../src/quick/speech.ts";
import { locate, parseSpec } from "../src/spec/pointer.ts";
import { applySpeech, messageOf } from "../src/spec/speech.ts";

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

const LONG: DiagnosticInfo = {
  severity: "error",
  code: "SNR-COMP-021",
  rules: [],
  message: "The sound would last 8.1 hours; the longest is 6 hours.",
  pointer: "/substrate/time",
};

test("f_324_the_spec_editor_names_the_pace_and_the_data", () => {
  const report: CompileReport = {
    ok: false,
    diagnostics: [LONG],
    counts: { errors: 1, warnings: 0, info: 0 },
    score: null,
  };
  assert.equal(
    applySpeech(t, { kind: "applied", report }),
    "Spec applied, not compiled: 1 error. First: SNR-COMP-021: The sound would last 8.1 hours; the longest is 6 hours. Use less data or a faster pace.",
  );
  // Too many events have the same code, but a faster pace does not help them.
  const events = { ...LONG, message: "Use less data.", pointer: null };
  assert.equal(messageOf(t, events), "Use less data.");
});

test("f_324_the_dialog_names_an_audification_only_where_one_can_be_heard", async () => {
  const readout = (codes: string[]) =>
    createMockTransport({
      audify_calculate: () => ({
        reply: "audify_readout" as const,
        k: 28_800_000,
        fsHz: 1 / 3600,
        samples: 87_672,
        series: "level",
        durationS: 10.959,
        bandHz: [0.09, 4000] as [number, number],
        audibleHz: null,
        codes,
      }),
    });
  assert.equal(
    await tooLongText(t, await connect(readout(["SNR-ENG-461"])), "d1"),
    "Open a file with fewer rows, or hear level as an audification of 11 seconds: the audification calculator in the Inspector makes one.",
  );
  const fewer = "Open a file with fewer rows.";
  const inaudible = await connect(readout(["SNR-ENG-462"]));
  assert.equal(await tooLongText(t, inaudible, "d1"), fewer);
  // The app core refuses: the rows are too far apart.
  const refused = await connect(createMockTransport({}));
  assert.equal(await tooLongText(t, refused, "d1"), fewer);
});

test("f_324_f8_finds_the_time_of_a_quick_spec_which_leaves_the_pace_open", () => {
  // As `spec_quick` writes it since B05-T10.
  const text = `{
  "substrate": {
    "time": {
      "field": "when"
    }
  }
}`;
  const place = locate(parseSpec(text), LONG.pointer ?? "");
  assert.equal(
    text.slice(place?.from, place?.to).replaceAll(/\s+/g, " "),
    '"time": { "field": "when" }',
  );
});
