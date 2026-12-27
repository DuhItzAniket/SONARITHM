// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// "Choose what to hear": the fields it offers and starts with, so Enter alone gives a
// simple time series, and what it says when there is nothing to hear.
import assert from "node:assert/strict";
import { test } from "node:test";

import type { DatasetSummary, FieldSummary } from "@sonarithm/ipc";
import { connect, createMockTransport } from "@sonarithm/ipc";

import { alongFor, choicesOf, kindOf, nothingYet } from "../src/quick/model.ts";
import { SpecStore } from "../src/spec/store.ts";

const field = (
  name: string,
  fieldType: string | null,
  role: string | null = null,
  dataType = "Float64",
): FieldSummary => ({
  name,
  fieldType,
  role,
  dataType,
  unit: null,
  concept: null,
});

const data = (...fields: FieldSummary[]): DatasetSummary => ({
  id: "d1",
  name: "data.csv",
  rows: 3,
  fields,
  diagnostics: [],
  chartSpec: null,
});

const picked = (dataset: DatasetSummary) => {
  const found = choicesOf(dataset);
  return "choices" in found
    ? [found.choices.value, found.choices.x]
    : found.refusal;
};

test("a time series starts with its value over its time, whatever the order", () => {
  const day = field("day", "temporal", "x", "Date32");
  const temp = field("temp", "quantitative", "y");
  assert.deepEqual(picked(data(day, temp)), ["temp", "day"]);
  assert.deepEqual(picked(data(temp, day)), ["temp", "day"]);
  const text = field("station", "nominal", "series", "Utf8");
  assert.deepEqual(picked(data(text, temp, day)), ["temp", "day"]);
});

test("without roles, a date plays along, else the first number does", () => {
  const a = field("a", "quantitative");
  const b = field("b", "quantitative");
  assert.deepEqual(picked(data(a, b)), ["b", "a"]);
  assert.deepEqual(
    picked(data(a, b, field("when", "temporal", null, "Date32"))),
    ["a", "when"],
  );
});

test("a function starts with y over x, and its slope can be chosen", () => {
  const fields = [
    field("x", "quantitative", "x"),
    field("y", "quantitative", "y"),
    field("dy", "quantitative"),
  ];
  assert.deepEqual(picked(data(...fields)), ["y", "x"]);
  assert.equal(alongFor(fields, "dy"), "x");
  assert.equal(alongFor(fields, "x"), "dy");
});

test("the only number is the value even when it is named like the x axis", () => {
  assert.deepEqual(
    picked(
      data(
        field("x", "quantitative", "x"),
        field("day", "temporal", null, "Date32"),
      ),
    ),
    ["x", "day"],
  );
});

test("data without two fields to use is refused with the reason", () => {
  const name = field("name", "nominal", null, "Utf8");
  assert.deepEqual(picked(data(name)), { reason: "no-numbers" });
  assert.deepEqual(picked(data()), { reason: "no-numbers" });
  assert.deepEqual(picked(data(name, field("sales", "quantitative"))), {
    reason: "one-field",
    field: "sales",
  });
  // A date alone is nothing to hear.
  assert.deepEqual(picked(data(field("day", "temporal"))), {
    reason: "no-numbers",
  });
});

test("a field without a type is read from its storage type", () => {
  const kinds = [
    "Int64",
    "UInt8",
    "Float32",
    "Decimal128(10, 2)",
    "Date32",
    "Timestamp(Millisecond, None)",
    "Utf8",
    "Boolean",
    "Interval(DayTime)",
  ].map((type) => kindOf(field("f", null, null, type)));
  assert.deepEqual(kinds, [
    "number",
    "number",
    "number",
    "number",
    "date",
    "date",
    "other",
    "other",
    "other",
  ]);
  // Numbers read as categories, such as postcodes, are not offered.
  assert.equal(kindOf(field("code", "nominal", null, "Int64")), "other");
});

test("what is missing is named, and nothing is claimed before the app core answers", () => {
  const spec = (id: string) =>
    JSON.stringify({ data: { source: { kind: "dataset", id } } });
  assert.equal(nothingYet(data(), null, undefined), null);
  assert.equal(nothingYet(null, null, false), "no-data");
  assert.equal(nothingYet(data(), null, false), "no-spec");
  assert.equal(nothingYet(data(), spec("d1"), false), "not-compiled");
  assert.equal(nothingYet(data(), spec("d1"), true), null);
  // A stream's spec is not applied to be heard, but listened to.
  const stream = '{"data":{"source":{"kind":"stream","url":"ws://x"}}}';
  assert.equal(nothingYet(data(), stream, false), "stream");
  assert.equal(nothingYet(data(), stream, false, true), "live");
  // A second file is open and the sound is still the first one's.
  assert.equal(nothingYet(data(), spec("d0"), true), "other-data");
  // Data of the spec's own is not the shown dataset's business.
  assert.equal(
    nothingYet(data(), '{"data":{"source":{"kind":"inline"}}}', true),
    null,
  );
  assert.equal(nothingYet(data(), "{", true), null);
});

/** A host whose quick spec is `text` over `before`, and whose compile answers `ok`. */
function host(ok: boolean, undoToken: number | null = 1) {
  const before = '{"specVersion":"0.1","name":"mine"}';
  const text = '{"specVersion":"0.1"}';
  const transport = createMockTransport({
    spec_get: () => ({ reply: "spec" as const, text: before, undoToken: null }),
    spec_quick: () => ({ reply: "spec" as const, text, undoToken }),
    history_undo: () => ({
      reply: "history" as const,
      token: 2,
      label: "Set spec",
      canUndo: false,
      canRedo: true,
      spec: { text: before, undoToken: null },
      corrections: null,
    }),
    compile: () => ({
      reply: "compile" as const,
      ok,
      diagnostics: ok
        ? []
        : [
            {
              severity: "error",
              code: "SNR-SPEC-032",
              rules: [],
              message: "The log scale has a value that is not above zero.",
              pointer: null,
            },
          ],
      counts: { errors: ok ? 0 : 1, warnings: 0, info: 0 },
      score: null,
    }),
  });
  const sent = () =>
    transport.requests
      .map(({ command }) => command)
      .filter((c) => ["spec_quick", "compile", "history_undo"].includes(c));
  return { transport, before, text, sent };
}
const choice = { dataset: "d1", x: "day", y: "temp" };

test("quick sets the app core's spec, then compiles it", async () => {
  const { transport, text, sent } = host(true);
  const store = new SpecStore(await connect(transport));
  const outcome = await store.quick(choice);
  assert.equal(outcome.kind, "made");
  assert.equal(store.snapshot().text, text);
  // To the spec editor it is a change made outside, so a draft is never lost.
  assert.equal(store.snapshot().applied, null);
  assert.deepEqual(sent(), ["spec_quick", "compile"]);
  const request = transport.requests.find((r) => r.command === "spec_quick");
  assert.deepEqual(request, { command: "spec_quick", args: choice });
});

test("a quick spec that makes no sound is undone, and says why", async () => {
  const { transport, before, sent } = host(false);
  const store = new SpecStore(await connect(transport));
  await store.refresh();
  assert.deepEqual(await store.quick(choice), {
    kind: "failed",
    cause: "The log scale has a value that is not above zero.",
    code: "SNR-SPEC-032",
    restored: true,
  });
  assert.equal(store.snapshot().text, before);
  assert.deepEqual(sent(), ["spec_quick", "compile", "history_undo"]);
  // The very spec the session had was no edit: an undo would take back something else.
  const same = host(false, null);
  const other = new SpecStore(await connect(same.transport));
  assert.equal((await other.quick(choice)).kind, "failed");
  assert.deepEqual(same.sent(), ["spec_quick", "compile"]);
});

test("a refused quick spec changes nothing and is not compiled", async () => {
  const transport = createMockTransport({});
  const store = new SpecStore(await connect(transport));
  const outcome = await store.quick({ dataset: "gone", x: "a", y: "b" });
  assert.equal(outcome.kind, "failed");
  assert.equal(store.snapshot().text, null);
  assert.ok(!transport.requests.some(({ command }) => command === "compile"));
});
