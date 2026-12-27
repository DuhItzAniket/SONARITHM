// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Applying the calculator's k to a track (C03-T08c; SDR-31): which tracks it can go to, and
// the one undoable patch it sends.
import assert from "node:assert/strict";
import { test } from "node:test";

import { audifySpec, audifyTracks, kPatch } from "../src/function/apply.ts";
import type { Json } from "../src/inspector/model.ts";
import { at } from "../src/inspector/model.ts";

const spec = {
  data: { source: { kind: "dataset", id: "d1" } },
  tracks: [
    { id: "f", mark: "glide", channels: { pitch: { field: "y" } } },
    { id: "a", mark: "audify", channels: { pitch: { field: "y" } } },
    { id: "b", mark: "audify", audify: { k: 100 } },
  ],
};

test("c03_t08c_only_audification_tracks_of_this_dataset_take_k", () => {
  assert.deepEqual(audifyTracks(spec, "d1"), [
    { index: 1, id: "a" },
    { index: 2, id: "b" },
  ]);
  assert.deepEqual(audifyTracks(spec, "d2"), [], "another dataset");
  assert.deepEqual(audifyTracks(null, "d1"), [], "no spec");
  const file = { ...spec, data: { source: { kind: "file", path: "x.csv" } } };
  assert.deepEqual(audifyTracks(file, "d1"), [], "not an open dataset");
});

test("c03_t08c_k_is_one_patch_building_audify_when_missing", () => {
  assert.deepEqual(kPatch(spec, 1, 2200), [
    { op: "add", path: "/tracks/1/audify", value: { k: 2200 } },
  ]);
  assert.deepEqual(kPatch(spec, 2, 2200), [
    { op: "add", path: "/tracks/2/audify/k", value: 2200 },
  ]);
});

test("f_324_an_audification_is_a_track_that_k_can_then_be_applied_to", () => {
  const made = JSON.parse(
    audifySpec({ id: "d7", name: "hours.csv" }, 28_800_000),
  ) as Json;
  assert.deepEqual(audifyTracks(made, "d7"), [
    { index: 0, id: "audification" },
  ]);
  // The k that the calculator shows is written, so the sound is the one it read out.
  assert.deepEqual(kPatch(made, 0, 5), [
    { op: "add", path: "/tracks/0/audify/k", value: 5 },
  ]);
  assert.equal(at(made, "/tracks/0/audify/k"), 28_800_000);
  assert.equal(at(made, "/name"), "hours.csv");
});
