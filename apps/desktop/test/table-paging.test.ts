// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The data table's windows and text (B04-T05): window arithmetic, the true row number as
// the row header, provenance in the words speech uses, and missing values said in words.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";
import type { DatasetSummary } from "@sonarithm/ipc";
import { IpcFailure, encodeView, readView } from "@sonarithm/ipc";

import {
  PROVENANCE_ID,
  ROW_NUMBER_COLUMN,
  WINDOW_ROWS,
  fieldColumnId,
  lastWindowStart,
  provenanceText,
  rangeText,
  steppedBy,
  windowOf,
  windowStart,
} from "../src/table/paging.ts";
import { rowsUnread, tableUnread } from "../src/table/unread.ts";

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

const DATASET: DatasetSummary = {
  id: "d1",
  name: "Readings",
  rows: 1_000_000,
  fields: [
    {
      name: "t",
      dataType: "f64",
      fieldType: null,
      role: null,
      unit: "s",
      concept: null,
    },
    {
      name: "station",
      dataType: "utf8",
      fieldType: null,
      role: null,
      unit: null,
      concept: null,
    },
  ],
  diagnostics: [],
  chartSpec: null,
};

void test("b04_t05 windows are aligned and the last one holds the last row", () => {
  assert.equal(windowStart(0), 0);
  assert.equal(windowStart(WINDOW_ROWS - 1), 0);
  assert.equal(windowStart(WINDOW_ROWS), WINDOW_ROWS);
  assert.equal(windowStart(500_000), 500_000);
  assert.equal(lastWindowStart(1_000_000), 999_000);
  assert.equal(lastWindowStart(1_001), 1_000);
  assert.equal(lastWindowStart(0), 0);
});

void test("b04_t05 the range names the loaded rows in the whole table", () => {
  assert.equal(
    rangeText(t, 10_000, 1_000, 1_000_000),
    "Rows 10,001 to 11,000 of 1,000,000",
  );
});

void test("a11y_03 the row header is the true row number and estimates say so", () => {
  const view = readView(
    encodeView({
      kind: 3,
      generation: 1,
      columns: [
        { name: "__snr_row", dataType: "i64", values: [500_000n, 500_001n] },
        {
          name: "t",
          dataType: "f64",
          values: [1.5, 2.25],
          validity: [true, false],
        },
        { name: "station", dataType: "utf8", values: ["North", "South"] },
        { name: "__snr_prov", dataType: "provenance", values: [0, 2] },
        {
          name: "__snr_conf",
          dataType: "confidence",
          values: [0, 0.8125],
          validity: [false, true],
        },
      ],
    }),
  );
  const window = windowOf(t, DATASET, view, 500_000);
  assert.deepEqual(
    window.columns.map((column) => column.id),
    [
      ROW_NUMBER_COLUMN,
      fieldColumnId("t"),
      fieldColumnId("station"),
      PROVENANCE_ID,
    ],
  );
  assert.equal(window.columns[0]?.isRowHeader, true);
  assert.equal(window.columns[1]?.name, "t (s)");
  const [first, second] = window.rows;
  assert.ok(first !== undefined && second !== undefined);
  assert.equal(first.cells[ROW_NUMBER_COLUMN], "500,001");
  assert.equal(second.cells[ROW_NUMBER_COLUMN], "500,002");
  assert.equal(first.cells[fieldColumnId("t")], "1.5");
  // A missing value is said in words, never a blank cell.
  assert.equal(second.cells[fieldColumnId("t")], "no value");
  assert.equal(first.cells[PROVENANCE_ID], "exact");
  assert.equal(
    second.cells[PROVENANCE_ID],
    "estimated from a chart image, confidence 0.81",
  );
});

/** F-330: a value that is there is shown, or named for what it is, and never called missing. */
void test("f_330 only a row without a value says that it has none", () => {
  const view = readView(
    encodeView({
      kind: 3,
      generation: 1,
      columns: [
        { name: "__snr_row", dataType: "i64", values: [0n, 1n, 2n] },
        {
          name: "price",
          dataType: "number",
          values: ["-12345678901234567890.50", "0", "18446744073709551615"],
          validity: [true, false, true],
        },
        {
          name: "parts",
          dataType: "notShown",
          values: [0, 1, 2],
          validity: [true, true, false],
        },
        { name: "others", dataType: "notShown", values: [1, 2, 3] },
        { name: "day", dataType: "utf8", values: ["10000-01-01", "a", "b"] },
      ],
    }),
  );
  const field = (name: string, dataType: string, unit: string | null) => ({
    name,
    dataType,
    fieldType: null,
    role: null,
    unit,
    concept: null,
  });
  const fields = [
    field("price", "Decimal128(22, 2)", "€"),
    field("parts", "List(Utf8)", null),
    field("others", "Duration(ms)", null),
  ];
  const window = windowOf(t, { ...DATASET, fields }, view, 0);
  const cells = (name: string) =>
    window.rows.map((row) => row.cells[fieldColumnId(name)]);
  assert.deepEqual(cells("price"), [
    "-12,345,678,901,234,567,890.50",
    "no value",
    "18,446,744,073,709,551,615",
  ]);
  assert.deepEqual(cells("parts"), [
    "list, not shown",
    "record, not shown",
    "no value",
  ]);
  assert.deepEqual(cells("others"), [
    "record, not shown",
    "raw data, not shown",
    "value of another type, not shown",
  ]);
  assert.equal(cells("day")[0], "10000-01-01");
  // Numbers stand to the right, and lengths of time name their unit in the heading.
  assert.deepEqual(
    window.columns.map(({ name, numeric }) => [name, numeric === true]),
    [
      ["Row", true],
      ["price (€)", true],
      ["parts", false],
      ["others (ms)", false],
      ["day", false],
    ],
  );
});

void test("a11y_24 provenance uses speech's words for every class", () => {
  assert.equal(provenanceText(t, 1, null), "calibrated");
  assert.equal(provenanceText(t, 5, null), "edited");
  assert.equal(
    provenanceText(t, 3, null),
    "estimated by a machine-learning model",
  );
  assert.equal(provenanceText(t, 6, null), "derived from other values");
});

test("b04_t05_f247 a key steps from the cell a jump goes to, and stays in the table", () => {
  const size = { rows: 2_500, columns: 4, page: 20 };
  const from = { row: 999, column: 2 };
  const to = (key: string, at = from) => {
    const cell = steppedBy(key, at, size);
    return cell === null ? null : [cell.row, cell.column];
  };
  assert.deepEqual(to("ArrowDown"), [1_000, 2]);
  assert.deepEqual(to("ArrowUp"), [998, 2]);
  assert.deepEqual(to("PageDown"), [1_019, 2]);
  assert.deepEqual(to("PageUp"), [979, 2]);
  assert.deepEqual(to("ArrowLeft"), [999, 1]);
  assert.deepEqual(to("ArrowRight"), [999, 3]);
  assert.deepEqual(to("Home"), [999, 1]);
  assert.deepEqual(to("End"), [999, 4]);
  const first = { row: 0, column: 1 };
  const last = { row: 2_499, column: 4 };
  for (const key of ["ArrowUp", "PageUp", "ArrowLeft", "Home"]) {
    assert.deepEqual(to(key, first), [0, 1]);
  }
  for (const key of ["ArrowDown", "PageDown", "ArrowRight", "End"]) {
    assert.deepEqual(to(key, last), [2_499, 4]);
  }
  for (const key of ["Enter", "Tab", " ", "a"]) assert.equal(to(key), null);
});

test("b04_t05 rows that cannot be read are said in plain words, never the app core's", () => {
  const failure = (code: string) =>
    new IpcFailure({
      code,
      message: "`C:/private/a.csv` cannot be read. See 03 §4 and `derive`.",
      hint: "C:/private",
      pointer: null,
    });
  assert.equal(
    rowsUnread(t, 1_001, 2_000, 1_000, failure("SNR-DATA-001")),
    "Rows 1,001 to 2,000 could not be read. You are still on row 1,000.",
  );
  assert.equal(
    rowsUnread(t, 1, 1_000, null, failure("SNR-DATA-050")),
    "Rows 1 to 1,000 could not be read. The column the rows are sorted by cannot be used.",
  );
  assert.equal(
    tableUnread(t, failure("SNR-APP-002")),
    "The table could not be read. The dataset is no longer open.",
  );
  assert.equal(
    tableUnread(t, failure("SNR-DATA-041")),
    "The table could not be read. The columns that say where the values came from are not valid.",
  );
  assert.equal(
    tableUnread(t, new Error("C:/private")),
    "The table could not be read.",
  );
});
