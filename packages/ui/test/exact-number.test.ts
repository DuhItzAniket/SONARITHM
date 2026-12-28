// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  everyDigit,
  mayBecomeExponent,
} from "../src/components/exact-number.ts";
import { parseQuantity } from "../src/components/quantity.ts";

const VALUES = [
  0,
  0.1,
  0.1 + 0.2,
  1 / 3,
  1e-7,
  1.5e-7,
  0.0001234,
  5e-324,
  1e21,
  2 ** 53,
  123456789.12345678,
  1.7976931348623157e308,
  -2.5e-10,
];

/** Reads the text of a number back by its parts, whatever the locale writes between them. */
function read(format: Intl.NumberFormat, value: number): number {
  const text = format
    .formatToParts(value)
    .map(({ type, value: part }) =>
      type === "decimal"
        ? "."
        : type === "minusSign"
          ? "-"
          : ["integer", "fraction"].includes(type)
            ? part
            : "",
    )
    .join("");
  return Number(text);
}

test("f_351_a_number_as_text_reads_back_as_the_same_number", () => {
  for (const locale of ["en-US", "de-DE", "fr-FR", "sv-SE", "de-CH", "ja-JP"]) {
    const format = new Intl.NumberFormat(locale, everyDigit());
    for (const value of VALUES) {
      assert.equal(read(format, value), value, `${locale}: ${String(value)}`);
    }
  }
  // Nothing is added that the number does not have.
  assert.equal(new Intl.NumberFormat("en-US", everyDigit()).format(0.1), "0.1");
});

test("f_351_a_field_that_chooses_its_digits_keeps_its_choice", () => {
  const own = { maximumFractionDigits: 1 };
  assert.equal(everyDigit(own), own);
  assert.deepEqual(everyDigit({ style: "unit", unit: "second" }), {
    maximumSignificantDigits: 21,
    style: "unit",
    unit: "second",
  });
});

test("f_351_an_exponent_can_be_typed_letter_by_letter", () => {
  const number = (text: string) => /^-?[\d,]*\.?\d*$/.test(text);
  for (const text of ["1e", "1e-", "1e-5", "1.5E+12", "-2,000e3"]) {
    assert.ok(mayBecomeExponent(text, number), text);
  }
  for (const text of ["e5", "1", "1e5e", "1e-5.5", "1x-5", "-e5", "1e12345"]) {
    assert.ok(!mayBecomeExponent(text, number), text);
  }
});

test("f_351_a_quantity_with_a_prefix_has_no_noise", () => {
  assert.equal(parseQuantity("0.3 ms", "s"), 0.0003);
  assert.equal(parseQuantity("1.1 kHz", "hz"), 1100);
  assert.equal(parseQuantity("0.0001234", "s"), 0.0001234);
  // Without a prefix nothing is rounded.
  assert.equal(parseQuantity("0.30000000000000004", "s"), 0.1 + 0.2);
});
