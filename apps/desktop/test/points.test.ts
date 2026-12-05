// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import type { ChartPointInfo } from "@sonarithm/ipc";
import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";

import { nextLowest, pointRows, sortPoints } from "../src/points/model.ts";

const locales = new URL(
  "../../../crates/sonarithm-i18n/locales/en-US/",
  import.meta.url,
);
const t = createLocalizer(
  SOURCE_LOCALE,
  readdirSync(locales)
    .filter((name) => name.endsWith(".ftl"))
    .sort()
    .map((name) => readFileSync(new URL(name, locales), "utf8")),
);

function point(
  row: number,
  y: number | null,
  confidence: number | null,
  lowest = false,
): ChartPointInfo {
  return {
    id: `rain#${String(row)}`,
    row,
    series: "rain",
    x: ["Jan", "Feb", "Mar", "Apr", "May"][row] ?? "?",
    y,
    provenance: confidence === null ? "user_edited" : "cv_estimate",
    confidence,
    lowest,
    at: null,
  };
}

const POINTS = [
  point(0, 10, 0.9),
  point(1, 20, 0.3, true),
  point(2, null, 0.2, true),
  point(3, 40, null),
  point(4, 50, 0.8),
];

test("c02_t11 rows say each point's provenance as speech does, and gaps as no value", () => {
  const rows = pointRows(t, POINTS);
  assert.equal(rows[1]?.id, "rain#1");
  assert.equal(
    rows[1]?.cells.provenance,
    "estimated from a chart image, confidence 0.30",
  );
  assert.equal(rows[3]?.cells.provenance, "edited");
  assert.equal(rows[2]?.cells.y, "no value");
  assert.equal(rows[1]?.cells.lowest, "yes");
});

test("c02_t11 sorting by provenance puts the least certain points first", () => {
  const sorted = sortPoints(POINTS, {
    column: "provenance",
    direction: "ascending",
  });
  assert.deepEqual(
    sorted.map((p) => p.row),
    [2, 1, 4, 0, 3],
    "an edited point has no confidence and goes last",
  );
  assert.deepEqual(
    sortPoints(POINTS, { column: "y", direction: "descending" }).map(
      (p) => p.row,
    ),
    [2, 4, 3, 1, 0],
  );
});

test("c02_t11 the next lowest-confidence point follows the cursor and wraps", () => {
  assert.equal(nextLowest(POINTS, null)?.row, 1);
  assert.equal(nextLowest(POINTS, 1)?.row, 2);
  assert.equal(nextLowest(POINTS, 2)?.row, 1, "wraps to the first");
  assert.equal(nextLowest([point(0, 1, 0.5)], null), null);
});
