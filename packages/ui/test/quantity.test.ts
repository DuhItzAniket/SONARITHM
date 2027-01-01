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

test("f_391_the_words_the_field_shows_or_says_read_around_a_number", () => {
  const pace = (x: number) => [
    `${String(x)} point${x === 1 ? "" : "s"} per second`,
  ];
  assert.equal(parseQuantity("7 points per second", null, "en-US", pace), 7);
  assert.equal(parseQuantity("7  Points per second ", null, "en-US", pace), 7);
  assert.equal(parseQuantity("1 point per second", null, "en-US", pace), 1);
  assert.equal(parseQuantity("7", null, "en-US", pace), 7);
  assert.equal(
    parseQuantity("7.5 points per second", null, "en-US", pace),
    7.5,
  );
  // Other words, and a digit after them, are still no number.
  assert.equal(parseQuantity("7 points per minute", null, "en-US", pace), null);
  assert.equal(
    parseQuantity("8 points per second5", null, "en-US", pace),
    null,
  );
  assert.equal(parseQuantity("points per second", null, "en-US", pace), null);
  // Words before the number, as other languages have them.
  const before = (x: number) => [`Tempo ${String(x)}/s`];
  assert.equal(parseQuantity("Tempo 7/s", null, "en-US", before), 7);
  assert.equal(parseQuantity("7/s", null, "en-US", before), null);
  // A symbol goes before the words, so its prefix counts.
  const hertz = (x: number) => [`${String(x)} Hz`, `${String(x)} hertz`];
  assert.equal(parseQuantity("1,200 hertz", "hz", "en-US", hertz), 1200);
  assert.equal(parseQuantity("1.2 kHz", "hz", "en-US", hertz), 1200);
  assert.equal(
    parseQuantity("60 MIDI", "midi", "en-US", (x) => [`${String(x)} MIDI`]),
    60,
  );
});

test("signs, spaces and exponents belong to the number", () => {
  assert.equal(parseQuantity("- 5 dB", "db"), -5);
  assert.equal(parseQuantity(".5 s", "s"), 0.5);
  assert.equal(parseQuantity("1 400 Hz", "hz"), 1400);
  assert.equal(parseQuantity("1.5e3 Hz", "hz"), 1500);
  assert.equal(parseQuantity("5\nHz", "hz"), null);
});

test("a very long text is read at once", () => {
  const long = 200_000;
  const start = performance.now();
  assert.equal(parseQuantity(`x${" ".repeat(long)}y`, "hz"), null);
  assert.equal(parseQuantity(`9${"0\t".repeat(long)}\nx`, "hz"), null);
  assert.equal(parseQuantity(`5 ${"x ".repeat(long)}`, "hz"), null);
  assert.ok(performance.now() - start < 2000);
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
