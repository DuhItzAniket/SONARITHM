// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// What the table's search sends to the app core (keyboard §5.18; ADR-0017 "Finding a cell").
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { createLocalizer } from "@sonarithm/i18n";

import { isTooLong, plainDecimal, queryOf } from "../src/table/find.ts";

const t = createLocalizer("en-US", [
  readFileSync(
    new URL(
      "../../../crates/sonarithm-i18n/locales/en-US/ui.ftl",
      import.meta.url,
    ),
    "utf8",
  ),
]);

test("a_number_is_read_as_the_locale_writes_it", () => {
  const cases: readonly (readonly [string, string, string | null])[] = [
    ["en-US", "28.7", "28.7"],
    ["en-US", " 1,234,567.5 ", "1234567.5"],
    ["en-US", "1234567.5", "1234567.5"],
    ["en-US", "+5", "5"],
    ["en-US", "-0", "-0"],
    ["en-US", "\u22125", "-5"],
    // Every digit of a 64-bit integer stays.
    ["en-US", "9007199254740993", "9007199254740993"],
    ["en-US", "9,007,199,254,740,993", "9007199254740993"],
    // Not numbers as this locale writes them: text only.
    ["en-US", "1,23", null],
    ["en-US", "1.234,5", null],
    ["en-US", "1e3", null],
    ["en-US", "0x10", null],
    ["en-US", "5.", null],
    ["en-US", ".5", null],
    ["en-US", "28.7 °C", null],
    ["en-US", "2026-03", null],
    ["en-US", "", null],
    ["de-DE", "1.234,5", "1234.5"],
    ["de-DE", "1,234", "1.234"],
    ["fr-FR", "1 234,5", "1234.5"],
    ["fr-FR", "1\u202f234,5", "1234.5"],
  ];
  for (const [locale, text, number] of cases) {
    assert.equal(plainDecimal(text, locale), number, `${locale}: ${text}`);
  }
});

test("the_tables_own_words_stand_for_true_false_and_a_missing_value", () => {
  const query = (text: string) => queryOf(t, text);
  assert.deepEqual(query(" No "), {
    text: "No",
    number: null,
    truth: false,
    missing: false,
  });
  assert.equal(query("yes").truth, true);
  assert.equal(query("No value").missing, true);
  // Only the whole word: "no" is not a missing value, and "now" is not false.
  assert.equal(query("no").missing, false);
  assert.equal(query("now").truth, null);
  assert.equal(query("28.7").number, "28.7");
});

test("a_text_is_measured_in_characters_as_the_app_core_does", () => {
  assert.equal(isTooLong("ä".repeat(256)), false);
  assert.equal(isTooLong("🙂".repeat(256)), false);
  assert.equal(isTooLong("ä".repeat(257)), true);
});
