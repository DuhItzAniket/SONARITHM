// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// "Listen live" (ADR-0017): which stream is meant, what the spec plays, what can be heard.
import assert from "node:assert/strict";
import { test } from "node:test";

import type { StreamFieldsInfo, StreamInfo } from "@sonarithm/ipc";

import { datasetRead } from "../src/spec/recompile.ts";
import {
  heardFields,
  listeningTo,
  newStream,
  nothingToHear,
  streamRead,
  timeFields,
} from "../src/streams/model.ts";

const stream = (id: string): StreamInfo => ({
  id,
  transport: "websocket",
  target: `ws://${id}`,
  topic: null,
  connection: "connected",
  notices: "active",
  received: 0,
  invalid: 0,
  repaired: 0,
  playable: false,
  quiet: false,
});

test("listen_live the new stream is the one that was not there, wherever it is", () => {
  const before = [stream("s1"), stream("s2")];
  // By ID, `s10` comes before `s2`.
  const after = [stream("s1"), stream("s10"), stream("s2")];
  assert.equal(newStream(before, after)?.id, "s10");
  assert.equal(newStream(after, after), null);
});

const spec = (source: unknown) => JSON.stringify({ data: { source } });

test("listen_live a spec's stream is read from its source, and only from it", () => {
  const live = spec({
    kind: "stream",
    transport: "mqtt",
    url: "mqtt://broker:1883",
    topic: "home/temp",
  });
  assert.deepEqual(streamRead(live), {
    transport: "mqtt",
    target: "mqtt://broker:1883",
    topic: "home/temp",
  });
  assert.equal(
    streamRead(spec({ kind: "stream", transport: "osc", port: 57120 }))?.target,
    "57120",
  );
  const data = spec({ kind: "dataset", id: "d1" });
  for (const other of [data, "{", "null", null]) {
    assert.equal(streamRead(other), null);
  }
  assert.equal(datasetRead(data), "d1");
  assert.equal(datasetRead(live), null);
});

test("listen_live the state is the app core's, for the stream heard only", () => {
  const state = {
    live: true,
    liveStream: "s1",
    liveWaiting: true,
    loaded: false,
    status: "playing",
  } as const;
  assert.equal(listeningTo(state, "s1"), "waiting");
  assert.equal(listeningTo({ ...state, liveWaiting: false }, "s1"), "playing");
  // The data has come, and "Listening live…" is being said before the sound.
  assert.equal(listeningTo({ ...state, loaded: true }, "s1"), "playing");
  assert.equal(listeningTo({ ...state, status: "paused" }, "s1"), "paused");
  assert.equal(listeningTo(state, "s2"), null);
  assert.equal(listeningTo({ ...state, live: false }, "s1"), null);
  assert.equal(listeningTo(null, "s1"), null);
});

const fields = (
  ...list: readonly (readonly [string, "number" | "text", boolean])[]
): StreamFieldsInfo => ({
  id: "s1",
  rows: 10,
  rowsPerS: 1,
  fields: list.map(([name, kind, time]) => ({
    name,
    kind,
    time,
    range: kind === "number" ? [0, 1] : null,
    domain: kind === "number" ? [0, 1] : null,
  })),
  suggested: null,
});

test("listen_live only numbers can be heard, and it is known only with rows", () => {
  const info = fields(["t", "number", true], ["state", "text", false]);
  assert.deepEqual(
    heardFields(info).map(({ name }) => name),
    ["t"],
  );
  assert.deepEqual(
    timeFields(info).map(({ name }) => name),
    ["t"],
  );
  assert.equal(nothingToHear(info), false);
  assert.equal(nothingToHear(fields(["state", "text", false])), true);
  assert.equal(nothingToHear(fields()), false);
  // A number field without a value yet has no range to start with, so it is not offered; but
  // its numbers may still come.
  const empty = {
    ...info,
    fields: info.fields.map((f) => ({ ...f, range: null, domain: null })),
  };
  assert.deepEqual(heardFields(empty), []);
  assert.equal(nothingToHear(empty), false);
});
