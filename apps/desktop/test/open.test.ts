// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Opening a data or chart file (C01-T13; ADR-0033's amendment, ADR-0017 "Opening files").
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  dropped,
  fileName,
  isImage,
  isProject,
  openOptions,
} from "../src/open/model.ts";

const NAMES = {
  all: "All",
  data: "Data",
  chart: "Charts",
  project: "Projects",
};

test("adr_0033 the open dialog asks for one file, never a folder or several", () => {
  const options = openOptions("Open", NAMES);
  assert.equal(options.multiple, false);
  assert.equal(options.directory, false);
  assert.deepEqual(
    options.filters.map((f) => f.name),
    ["All", "Data", "Charts", "Projects"],
  );
  const [all, data, charts, projects] = options.filters;
  assert.ok(all && data && charts && projects);
  // The first filter shows every file the dialog can open.
  assert.deepEqual(
    new Set(all.extensions),
    new Set([...data.extensions, ...charts.extensions, ...projects.extensions]),
  );
  assert.ok(data.extensions.includes("csv"));
  assert.ok(charts.extensions.includes("svg"));
  assert.deepEqual(projects.extensions, ["sonarithm"]);
});

test("c01_t13 only a file name is shown, from either kind of path", () => {
  assert.equal(fileName("C:\\Users\\someone\\rain.svg"), "rain.svg");
  assert.equal(fileName("/home/someone/rain.csv"), "rain.csv");
  assert.equal(fileName("rain.json"), "rain.json");
});

test("c01_t13 projects and chart images are told apart from data and charts", () => {
  assert.ok(isProject("C:/work/study.sonarithm"));
  assert.ok(isProject(" study.SONARITHM "));
  assert.ok(!isProject("study.csv"));
  assert.ok(isImage("rain.PNG"));
  assert.ok(isImage("rain.jpeg"));
  assert.ok(!isImage("rain.svg"));
});

test("c01_t13 a drop opens the first file and says when there were more", () => {
  assert.deepEqual(dropped(["a.csv", "b.svg"]), { path: "a.csv", more: true });
  assert.deepEqual(dropped(["a.csv"]), { path: "a.csv", more: false });
  assert.equal(dropped([]), null);
});
