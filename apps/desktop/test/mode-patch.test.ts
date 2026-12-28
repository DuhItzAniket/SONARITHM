// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The edit that changes the mode (B05-T06, F-341): it never leaves musical settings in a mode
// that refuses them.
import assert from "node:assert/strict";
import { test } from "node:test";

import { MODES, modePatch } from "../src/spec/mode-patch.ts";

const SCALE = { quantize: { scale: "C major pentatonic" } };
const text = (music: unknown) =>
  JSON.stringify({ specVersion: "0.4", mode: "presentation", music });

test("sdr_10_leaving_presentation_takes_the_musical_settings_with_it", () => {
  const drop = { op: "remove", path: "/music" };
  for (const mode of MODES.filter((m) => m !== "presentation")) {
    assert.deepEqual(modePatch(text(SCALE), mode), {
      patch: [{ op: "add", path: "/mode", value: mode }, drop],
      removed: "scale",
    });
  }
  // The default is analysis, so a reset leaves Presentation too.
  assert.deepEqual(modePatch(text({ tempo: { bpm: 96 } }), null), {
    patch: [{ op: "remove", path: "/mode" }, drop],
    removed: "settings",
  });
});

test("sdr_36_a_mode_change_without_musical_settings_changes_the_mode_alone", () => {
  assert.deepEqual(modePatch(text(SCALE), "presentation"), {
    patch: [{ op: "add", path: "/mode", value: "presentation" }],
    removed: null,
  });
  assert.deepEqual(modePatch('{"specVersion":"0.4"}', "monitoring"), {
    patch: [{ op: "add", path: "/mode", value: "monitoring" }],
    removed: null,
  });
  assert.deepEqual(modePatch("{}", null), { patch: [], removed: null });
});
