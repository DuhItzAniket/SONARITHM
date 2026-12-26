// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Dates, instants and years in the plot and the explorer (keyboard §6): a person reads and
// types them as a calendar has them, never as the numbers they are kept as.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";
import type { FieldSummary } from "@sonarithm/ipc";

import type { XKind } from "../src/plot/calendar.ts";
import {
  explorerX,
  parseX,
  ticksOf,
  xKindOf,
  xText,
} from "../src/plot/calendar.ts";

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

const field = (
  dataType: string,
  fieldType: string | null = "temporal",
): FieldSummary => ({
  name: "at",
  dataType,
  fieldType,
  role: null,
  unit: null,
  concept: null,
});
const DATE: XKind = { kind: "date" };
const MS: XKind = { kind: "instant", perSecond: 1e3 };
const SECONDS: XKind = { kind: "instant", perSecond: 1 };
/** 1 January 2026. */
const DAY = 20_454;
const NOON_S = (DAY + 0.5) * 86_400;

test("an x field is read from its storage type, in the plot's own unit", () => {
  assert.deepEqual(xKindOf(field("Date32")), DATE);
  assert.deepEqual(xKindOf(field("Date64")), MS);
  // Arrow's long names and its short ones.
  for (const [type, perSecond] of [
    ["Timestamp(Second, None)", 1],
    ["Timestamp(s)", 1],
    ["Timestamp(Millisecond, None)", 1e3],
    ['Timestamp(ms, "UTC")', 1e3],
    ["Timestamp(µs)", 1e6],
    ["Timestamp(Nanosecond, None)", 1e9],
  ] as const) {
    assert.deepEqual(xKindOf(field(type)), { kind: "instant", perSecond });
  }
  assert.deepEqual(xKindOf(field("Int64")), { kind: "year" });
  assert.deepEqual(xKindOf(field("Int64", "quantitative")), { kind: "number" });
  assert.deepEqual(xKindOf(field("Utf8", null)), { kind: "number" });
});

test("a date is worded as the announcements word it", () => {
  assert.equal(xText(t, DATE, DAY), "January 1, 2026");
  // Where a zoom ends within a day, that day.
  assert.equal(xText(t, DATE, DAY + 0.9), "January 1, 2026");
  assert.equal(xText(t, DATE, -1), "December 31, 1969");
  assert.equal(xText(t, MS, NOON_S * 1e3), "January 1, 2026, 12:00:00");
  assert.equal(xText(t, SECONDS, NOON_S), "January 1, 2026, 12:00:00");
  assert.equal(xText(t, { kind: "year" }, 1980), "1980");
  assert.equal(xText(t, { kind: "number" }, 20_454.1234), "20,454.123");
});

test("the axis marks days, and the time within one", () => {
  const days = ticksOf("en-US", DATE);
  assert.deepEqual(days?.text([DAY, DAY + 1], 1), ["Jan 1", "Jan 2"]);
  // Two years on one axis: each mark names its own.
  assert.deepEqual(days.text([DAY - 1, DAY], 1), [
    "Dec 31, 2025",
    "Jan 1, 2026",
  ]);
  assert.ok(
    days.steps?.every((step) => step >= 1),
    "never part of a day",
  );
  const instants = ticksOf("en-US", MS);
  const hour = 3_600_000;
  const midnight = DAY * 24 * hour;
  assert.deepEqual(instants?.text([midnight, midnight + 6 * hour], 6 * hour), [
    "Jan 1",
    "06:00",
  ]);
  assert.deepEqual(instants.text([midnight + 15_000], 15_000), ["00:00:15"]);
  assert.deepEqual(ticksOf("en-US", { kind: "year" })?.text([1980], 1), [
    "1980",
  ]);
  assert.equal(ticksOf("en-US", { kind: "number" }), null);
});

test("a typed date is checked against the calendar", () => {
  assert.equal(parseX(DATE, " 2026-01-01 "), DAY);
  assert.equal(parseX(DATE, "2026-1-1"), DAY);
  for (const wrong of ["", "20454", "2026-02-30", "2026-13-01", "January 1"]) {
    assert.equal(parseX(DATE, wrong), null, wrong);
  }
  // A time means nothing on an axis of days.
  assert.equal(parseX(DATE, "2026-01-01 12:00"), null);
  assert.equal(parseX(SECONDS, "2026-01-01 12:00"), NOON_S);
  assert.equal(parseX(SECONDS, "2026-01-01"), DAY * 86_400);
  assert.equal(parseX(SECONDS, "2026-01-01 24:00"), null);
  // As the table writes an instant.
  assert.equal(parseX(MS, "2026-01-01T12:00:00Z"), NOON_S * 1e3);
  assert.equal(parseX({ kind: "number" }, "2026-01-01"), null);
});

test("the explorer's x is the spec's time field, with instants in seconds", () => {
  const spec = (name: string) =>
    JSON.stringify({ substrate: { time: { field: name } } });
  assert.deepEqual(explorerX(spec("at"), [field("Date32")]), DATE);
  assert.deepEqual(
    explorerX(spec("at"), [field("Timestamp(Millisecond, None)")]),
    SECONDS,
  );
  for (const text of [null, "{", "{}", spec("other")]) {
    assert.deepEqual(explorerX(text, [field("Date32")]), { kind: "number" });
  }
});
