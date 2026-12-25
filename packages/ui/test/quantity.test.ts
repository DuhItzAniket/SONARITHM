// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Typed quantities (#389, B05-T02): a value with or without its unit, with SI prefixes, in
// the user's locale.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  isPartialQuantity,
  parseQuantity,
} from "../src/components/quantity.ts";

test("a number reads with or without its unit", () => {
  assert.equal(parseQuantity("1400", "hz"), 1400);
  assert.equal(parseQuantity("1400 Hz", "hz"), 1400);
  assert.equal(parseQuantity("1400hz", "hz"), 1400);
  assert.equal(parseQuantity("−12 dB", "db"), -12);
  assert.equal(parseQuantity("0.5", null), 0.5);
});

test("si prefixes convert to the field's unit", () => {
  assert.equal(parseQuantity("1.2 kHz", "hz"), 1200);
  assert.equal(parseQuantity("250 ms", "s"), 0.25);
  assert.equal(parseQuantity("0.25 s", "ms"), 250);
});

test("grouping and the decimal sign follow the locale", () => {
  assert.equal(parseQuantity("1,400 Hz", "hz"), 1400);
  assert.equal(parseQuantity("1.400,5 Hz", "hz", "de-DE"), 1400.5);
  assert.equal(parseQuantity("1,2 kHz", "hz", "de-DE"), 1200);
});

test("text that is not a number in the unit does not read", () => {
  assert.equal(parseQuantity("", "hz"), null);
  assert.equal(parseQuantity("loud", "db"), null);
  assert.equal(parseQuantity("3 s", "hz"), null);
  assert.equal(parseQuantity("1400 Hz", null), null);
  assert.equal(parseQuantity("1.2.3", "hz"), null);
});

test("partial input that could still become a quantity is allowed while typing", () => {
  assert.ok(isPartialQuantity(""));
  assert.ok(isPartialQuantity("1."));
  assert.ok(isPartialQuantity("1.2 k"));
  assert.ok(isPartialQuantity("−"));
  assert.ok(!isPartialQuantity("hello world"));
});
