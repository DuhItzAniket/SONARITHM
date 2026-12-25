// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// What Undo and Redo say (B05-T03; #528 review): the one history holds spec edits and
// chart-point corrections (C02-T11), and each is said as what it is.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";

import { historySpeech } from "../src/spec/speech.ts";

const dir = new URL(
  "../../../crates/sonarithm-i18n/locales/en-US/",
  import.meta.url,
);
const t = createLocalizer(
  SOURCE_LOCALE,
  readdirSync(dir)
    .filter((name) => name.endsWith(".ftl"))
    .sort()
    .map((name) => readFileSync(new URL(name, dir), "utf8")),
);

test("undo and redo of a correction say correction, not spec change", () => {
  const correction = {
    kind: "stepped",
    label: "Correct Series 1#3 to 50",
    correction: true,
  } as const;
  assert.equal(
    historySpeech(t, "undo", correction),
    "Undid correction: Correct Series 1#3 to 50",
  );
  assert.equal(
    historySpeech(t, "redo", correction),
    "Redid correction: Correct Series 1#3 to 50",
  );
});

test("undo and redo of a spec edit say spec change", () => {
  const edit = {
    kind: "stepped",
    label: "Set Mode",
    correction: false,
  } as const;
  assert.equal(historySpeech(t, "undo", edit), "Undid spec change: Set Mode");
  assert.equal(historySpeech(t, "redo", edit), "Redid spec change: Set Mode");
  assert.equal(
    historySpeech(t, "undo", { kind: "nothing" }),
    "Nothing to undo.",
  );
});
