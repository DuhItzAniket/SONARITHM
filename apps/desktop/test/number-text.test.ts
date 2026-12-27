// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import { shownNumber } from "../src/number-text.ts";

const text = (value: number, decimals?: number) => {
  const { number, ...digits } = shownNumber(value, decimals);
  return new Intl.NumberFormat("en-US", digits).format(number);
};

test("f_351_a_typed_number_is_said_as_it_is_kept", () => {
  for (const [value, shown] of [
    [50, "50"],
    [0, "0"],
    [0.0001234, "0.0001234"],
    [-2.5e-7, "-0.00000025"],
    [28_800_000, "28,800,000"],
    [123456.789, "123,456.789"],
    [1e21, "1,000,000,000,000,000,000,000"],
  ] as const) {
    assert.equal(text(value), shown);
  }
});

test("f_351_a_long_number_is_rounded_but_never_to_nothing", () => {
  assert.equal(text(52.573648213377), "52.574");
  assert.equal(text(52.573648213377, 6), "52.573648");
  assert.equal(text(0.1 + 0.2), "0.3");
  assert.equal(text(0.0000123456789012), "0.00001235");
  assert.equal(text(2 / 3e9), "0.0000000006667");
});
