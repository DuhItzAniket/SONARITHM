// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The open data (B05-T09; F-300, F-301): which file is meant, what a save puts into the
// project file, what a close loses, and that a plain Save copies nothing unnamed.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";
import type { ProjectDatasetInfo, ProjectSummary } from "@sonarithm/ipc";

import {
  dataChoice,
  dataLabels,
  losses,
  lossText,
  neighbour,
  unusedData,
} from "../src/project/data.ts";
import type { Outcome, ProjectPort } from "../src/project/flow.ts";
import { ProjectFlow } from "../src/project/flow.ts";
import { outcomeSpeech } from "../src/project/speech.ts";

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

const data = (
  id: string,
  name: string,
  over: Partial<ProjectDatasetInfo> = {},
): ProjectDatasetInfo => ({
  id,
  name,
  linked: false,
  canLink: true,
  available: true,
  ...over,
});

function project(over: Partial<ProjectSummary> = {}): ProjectSummary {
  return {
    name: "Work",
    fileName: "Work.sonarithm",
    unsaved: false,
    unsavedWork: false,
    embedsData: true,
    needsDataChoice: false,
    tutorial: false,
    specs: ["main"],
    activeSpec: "main",
    datasets: [],
    diagnostics: [],
    ...over,
  };
}

const reads = (id: string) =>
  JSON.stringify({ data: { source: { kind: "dataset", id } } });

const A = data("d1", "a.csv");
const B = data("d2", "b.csv");
const F = data("d3", "f(x) = x", { canLink: false });

test("f_300 two files of one name are numbered in the order they were opened", () => {
  const labels = dataLabels(t, [A, B, data("d9", "a.csv")]);
  assert.deepEqual(
    [...labels.values()],
    ["a.csv (1 of 2)", "b.csv", "a.csv (2 of 2)"],
  );
});

test("f_300 each choice of a save names its data", () => {
  const all = [A, B, F];
  const choice = dataChoice(t, dataLabels(t, all), all, [B]);
  assert.deepEqual(choice, {
    offered: true,
    embed:
      "Includes the data of: a.csv, b.csv, f(x) = x. Anyone you give the file to can read it. The spec does not use: b.csv.",
    link: "Links to: a.csv, b.csv. The project keeps only where the files are, starting from its own folder, so it can hold folder names. It needs those files to stay where they are, unchanged. Anyone you give it to needs them too. Included all the same, because there is no file to link to: f(x) = x. The spec does not use: b.csv.",
  });
  // Nothing from a file: there is no choice, but the data is still named.
  assert.deepEqual(dataChoice(t, dataLabels(t, [F]), [F], []), {
    offered: false,
    embed:
      "Includes the data of: f(x) = x. Anyone you give the file to can read it.",
    link: "Included all the same, because there is no file to link to: f(x) = x.",
  });
  assert.equal(dataChoice(t, new Map(), [], []).embed, "");
  // What came from a live stream is kept by neither choice.
  const live = dataChoice(t, dataLabels(t, [A]), [A], [], "ws://localhost:1");
  for (const text of [live.embed, live.link]) {
    assert.ok(
      text.endsWith(
        "Data from the live stream ws://localhost:1 is not saved, only where it comes from.",
      ),
    );
  }
});

test("f_300 unavailable data is never said to be included", () => {
  const lost = data("d4", "gone.csv", { linked: true, available: false });
  assert.equal(
    dataChoice(t, dataLabels(t, [lost]), [lost], []).embed,
    "Unavailable, so only linked: gone.csv.",
  );
});

test("f_300 data is called unused only when that is known", () => {
  const both = project({ datasets: [A, B] });
  assert.deepEqual(unusedData(both, reads("d1")), [B]);
  assert.deepEqual(unusedData(both, null), []);
  // Another spec of the project may read it, and the UI cannot see that one.
  assert.deepEqual(
    unusedData({ ...both, specs: ["main", "other"] }, reads("d1")),
    [],
  );
});

test("f_300 a close loses nothing for a file that can be opened again", () => {
  assert.deepEqual(losses(A, reads("d2"), null), []);
  assert.deepEqual(losses(A, null, { edits: 0, calibration: false }), []);
  assert.deepEqual(
    losses({ ...A, canLink: false }, reads("d1"), {
      edits: 2,
      calibration: true,
    }).map((loss) => lossText(t, loss)),
    [
      "The spec plays this data. It cannot make the sound again without it.",
      "Its 2 corrections are lost.",
      "Its calibration is lost.",
      "SONARITHM knows no file to open it from again.",
    ],
  );
});

test("f_300 the next item takes the place of a closed one, else the last", () => {
  const items = [A, B, F];
  assert.equal(neighbour(items, "d1"), B);
  assert.equal(neighbour(items, "d3"), B);
  assert.equal(neighbour([A], "d1"), null);
});

/** A flow whose app core saves whatever is open, as `project_save` does. */
function setup(start: ProjectSummary) {
  const calls: string[] = [];
  const outcomes: Outcome[] = [];
  let now = start;
  const given = (call: string) => {
    calls.push(call);
    return Promise.resolve(now);
  };
  const port: ProjectPort = {
    current: () => Promise.resolve(now),
    create: () => given("create"),
    open: () => given("open"),
    openRecent: () => given("recent"),
    recover: () => given("recover"),
    tutorial: () => given("tutorial"),
    chooseData: (embed) => {
      now = { ...now, embedsData: embed, needsDataChoice: false };
      return given(`data ${String(embed)}`);
    },
    save: () => given("save"),
    saveAs: () => given("saveAs"),
  };
  const flow = new ProjectFlow(
    port,
    {
      report: (outcome) => outcomes.push(outcome),
      replaced: () => undefined,
      moved: () => undefined,
      leaving: () => undefined,
    },
    () => false,
  );
  flow.accept(start);
  return {
    flow,
    calls,
    said: () => outcomes.map((outcome) => outcomeSpeech(t, outcome).text),
    /** The app core has another dataset open, or other settings. */
    change: (next: Partial<ProjectSummary>) => {
      now = { ...now, unsaved: true, unsavedWork: true, ...next };
      flow.accept(now);
    },
  };
}

const settled = () => new Promise((resolve) => setTimeout(resolve, 0));

test("f_301 save asks before it copies a new file into a project with its data", async () => {
  const { flow, calls, said, change } = setup(project({ datasets: [A] }));
  change({ datasets: [A, B] });
  let done = flow.save();
  await settled();
  assert.equal(flow.snapshot().prompt?.kind, "data");
  flow.answerData(null);
  assert.equal(await done, false);
  assert.deepEqual(calls, []);

  done = flow.save();
  await settled();
  flow.answerData(true);
  assert.equal(await done, true);
  assert.deepEqual(calls, ["data true", "save"]);
  // The question named it, so the result does not say it again.
  assert.deepEqual(said(), ["Work.sonarithm saved."]);
  // The file holds it now, so the next Save asks nothing.
  assert.equal(await flow.save(), true);
  assert.deepEqual(calls, ["data true", "save", "save"]);
});

test("f_301 a save that adds a link or a function says so", async () => {
  const { flow, said, change } = setup(
    project({ embedsData: false, datasets: [{ ...A, linked: true }] }),
  );
  change({ datasets: [{ ...A, linked: true }, { ...B, linked: true }, F] });
  assert.equal(await flow.save(), true);
  assert.deepEqual(said(), [
    "Work.sonarithm saved. It now includes the data of: f(x) = x. It now links to: b.csv.",
  ]);
});

test("f_301 a project first seen with changes names all of its data", async () => {
  const { flow } = setup(
    project({ unsaved: true, unsavedWork: true, datasets: [A] }),
  );
  void flow.save();
  await settled();
  assert.equal(flow.snapshot().prompt?.kind, "data");
});

test("f_301 another project forgets what the last one's file held", async () => {
  const { flow, change } = setup(project({ datasets: [A] }));
  change({
    fileName: null,
    embedsData: null,
    datasets: [A],
    unsavedWork: false,
  });
  assert.equal(await flow.create(), true);
  assert.equal(flow.snapshot().saved.size, 0);
});
