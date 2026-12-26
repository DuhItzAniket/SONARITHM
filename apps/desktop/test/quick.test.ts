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

test("quick sets the app core's spec, then compiles it", async () => {
  const text = '{"specVersion":"0.1"}';
  const transport = createMockTransport({
    spec_quick: () => ({ reply: "spec" as const, text, undoToken: 1 }),
    compile: () => ({
      reply: "compile" as const,
      ok: true,
      diagnostics: [],
      counts: { errors: 0, warnings: 0, info: 0 },
      score: null,
    }),
  });
  const store = new SpecStore(await connect(transport));
  const outcome = await store.quick({ dataset: "d1", x: "day", y: "temp" });
  assert.equal(outcome.kind, "applied");
  assert.equal(store.snapshot().text, text);
  // To the spec editor it is a change made outside, so a draft is never lost.
  assert.equal(store.snapshot().applied, null);
  assert.deepEqual(
    transport.requests
      .filter(({ command }) => ["spec_quick", "compile"].includes(command))
      .map((request) => ("args" in request ? request.args : null)),
    [{ dataset: "d1", x: "day", y: "temp" }, null],
  );
});

test("a refused quick spec changes nothing and is not compiled", async () => {
  const transport = createMockTransport({});
  const store = new SpecStore(await connect(transport));
  const outcome = await store.quick({ dataset: "gone", x: "a", y: "b" });
  assert.equal(outcome.kind, "notApplied");
  assert.equal(store.snapshot().text, null);
  assert.ok(!transport.requests.some(({ command }) => command === "compile"));
});
