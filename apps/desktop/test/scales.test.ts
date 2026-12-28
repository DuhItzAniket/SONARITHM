// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The scale of a spec in the inspector (C04-T09; RFC-0004 §7, SDR-10).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import type { Json } from "../src/inspector/model.ts";
import { applyPatch, noScalePatch, setPatch } from "../src/inspector/model.ts";
import {
  QUANTIZE,
  SCALE_MODES,
  TONICS,
  scaleOf,
} from "../src/inspector/scales.ts";

test("rfc_0004_the_modes_are_those_of_the_spec_crate", () => {
  const source = readFileSync(
    new URL("../../../crates/sonarithm-spec/src/v02.rs", import.meta.url),
    "utf8",
  );
  const table = /pub const MODES[^=]*= &\[\n(.*?)\n\];/s.exec(source)?.[1];
  assert.ok(table !== undefined);
  assert.deepEqual(
    [...table.matchAll(/^ *\("([^"]+)",/gm)].map(([, name]) => name),
    [...SCALE_MODES],
  );
});

test("rfc_0004_a_scale_is_read_as_it_was_written", () => {
  for (const tonic of TONICS) {
    for (const mode of SCALE_MODES) {
      assert.deepEqual(scaleOf(`${tonic} ${mode}`), {
        kind: "named",
        tonic,
        mode,
      });
    }
  }
  // The spec also takes flats: the same keys, by their other name.
  for (const [flat, sharp] of [
    ["Bb", "A#"],
    ["Cb", "B"],
    ["Fb", "E"],
    ["B#", "C"],
  ] as const) {
    assert.deepEqual(scaleOf(`${flat} minor`), {
      kind: "named",
      tonic: sharp,
      mode: "minor",
    });
  }
});

test("a_scale_that_only_the_spec_can_state_stays_and_is_not_named", () => {
  assert.equal(scaleOf(undefined), null);
  for (const value of [
    { tonic: "D", cents: [0, 150, 350] },
    "H major",
    "C",
    "C ionian",
    "Cx major",
    "",
  ] as const satisfies readonly Json[]) {
    assert.deepEqual(scaleOf(value), { kind: "custom" }, JSON.stringify(value));
  }
});

test("sdr_10_taking_the_scale_away_leaves_nothing_of_it", () => {
  const bare: Json = { mode: "presentation" };
  const path = `${QUANTIZE}/scale`;
  const set = applyPatch(bare, setPatch(bare, path, "C major"));
  assert.deepEqual(set, {
    mode: "presentation",
    music: { quantize: { scale: "C major" } },
  });
  assert.deepEqual(applyPatch(set, noScalePatch(set)), bare);
  assert.deepEqual(noScalePatch(bare), []);
  // A tempo is not the scale's to take away, and a tuning goes with it.
  const more: Json = {
    music: {
      tempo: { bpm: 96 },
      quantize: { scale: "C major", tuning: { cents: [0] } },
    },
  };
  assert.deepEqual(applyPatch(more, noScalePatch(more)), {
    music: { tempo: { bpm: 96 } },
  });
  // Another scale leaves the tuning as it was.
  assert.deepEqual(setPatch(more, path, "D minor"), [
    { op: "add", path, value: "D minor" },
  ]);
});
