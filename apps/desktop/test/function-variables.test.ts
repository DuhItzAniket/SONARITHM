// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The names in a function that stand for numbers (C03-T08): which refusals are helped by a
// value, and which names of an expression have one.
import assert from "node:assert/strict";
import { test } from "node:test";

import { firstStep, namesIn, unknownName } from "../src/function/variables.ts";

const NAME = { code: "SNR-ENG-401" };

test("c03_t08_a_value_is_offered_only_for_a_name_that_can_have_one", () => {
  assert.deepEqual(unknownName("a*x^2", NAME, [1, 1]), { name: "a", at: 1 });
  assert.deepEqual(unknownName("x + rate_1", NAME, [5, 6]), {
    name: "rate_1",
    at: 5,
  });
  // A name with a bracket after it is a function that does not exist, and `log` is refused
  // because it has two meanings: a value helps neither.
  assert.equal(unknownName("sn(x)", NAME, [1, 2]), null);
  assert.equal(unknownName("sn (x)", NAME, [1, 2]), null);
  assert.equal(unknownName("log*x", NAME, [1, 3]), null);
  // Another refusal at a name, and one without a place.
  assert.equal(unknownName("a*x", { code: "SNR-ENG-400" }, [1, 1]), null);
  assert.equal(unknownName("a*x", NAME, null), null);
  // Places count characters, not UTF-16 units.
  assert.deepEqual(unknownName("𝑥 + b", NAME, [5, 1]), { name: "b", at: 5 });
});

test("c03_t08_a_value_goes_with_its_name_and_comes_back_with_it", () => {
  const values = { a: 2, b: 3, rate: 4 };
  assert.deepEqual(namesIn("b*x + a*b", values), ["b", "a"]);
  assert.deepEqual(namesIn("x", values), []);
  // A whole name, never a part of one, nor what an object has by itself.
  assert.deepEqual(namesIn("ab*x + rate2 + toString", values), []);
});

test("c03_t08_the_first_step_is_a_short_number_near_a_thousandth_of_the_range", () => {
  assert.equal(firstStep(-10, 10), 0.02);
  assert.equal(firstStep(0, 2 * Math.PI), 0.006);
  assert.equal(firstStep(0, 0.001), 0.000001);
  // Without a usable range there is still a number to change.
  assert.equal(firstStep(1, 1), 0.01);
  assert.equal(firstStep(Number.NaN, 1), 0.01);
});
