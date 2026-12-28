// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The project flow (B05-T09): nothing is lost silently, no file is replaced unasked, and
// each outcome is said once, by file name alone.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";

import type { Outcome, ProjectPort } from "../src/project/flow.ts";
import { ProjectFlow } from "../src/project/flow.ts";
import {
  plainMessage,
  projectNotes,
  recentEntries,
  saveTarget,
  unsavedText,
  windowTitle,
} from "../src/project/model.ts";
import { outcomeSpeech } from "../src/project/speech.ts";
import type { ProjectSummary } from "@sonarithm/ipc";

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

function project(over: Partial<ProjectSummary> = {}): ProjectSummary {
  return {
    name: "Temperatures",
    fileName: "Temperatures.sonarithm",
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

const CHANGED = project({ unsaved: true, unsavedWork: true });
const UNNAMED = project({
  name: "Untitled",
  fileName: null,
  unsaved: true,
  unsavedWork: true,
});

/** A flow over a scripted app core that records what it was asked to do. */
function setup(
  start: ProjectSummary | null,
  over: Partial<ProjectPort> = {},
  draft = false,
) {
  const calls: string[] = [];
  const outcomes: Outcome[] = [];
  const replaced: ProjectSummary[] = [];
  const leaving: boolean[] = [];
  const port: ProjectPort = {
    // The app core knows the project; one it cannot describe rejects.
    current: () =>
      start === null
        ? Promise.reject(new Error("No answer."))
        : Promise.resolve(flow.snapshot().project ?? start),
    recover: (id) => {
      calls.push(`recover ${String(id)}`);
      return Promise.resolve(UNNAMED);
    },
    tutorial: () => {
      calls.push("tutorial");
      return Promise.resolve(
        project({ name: "Untitled", fileName: null, tutorial: true }),
      );
    },
    chooseData: (embed) => {
      calls.push(`data ${String(embed)}`);
      return Promise.resolve(project({ embedsData: embed }));
    },
    create: () => {
      calls.push("create");
      return Promise.resolve(UNNAMED);
    },
    open: (path) => {
      calls.push(`open ${path}`);
      return Promise.resolve(project({ name: "Other" }));
    },
    openRecent: (index) => {
      calls.push(`recent ${String(index)}`);
      return Promise.resolve(project({ name: "Other" }));
    },
    save: () => {
      calls.push("save");
      return Promise.resolve(project());
    },
    saveAs: (path, { embed, overwrite }) => {
      calls.push(`saveAs ${path} ${String(embed)} ${String(overwrite)}`);
      return Promise.resolve(project());
    },
    ...over,
  };
  const flow = new ProjectFlow(
    port,
    {
      report: (outcome) => outcomes.push(outcome),
      replaced: (next) => replaced.push(next),
      moved: () => calls.push("moved"),
      leaving: (on) => leaving.push(on),
    },
    () => draft,
  );
  if (start !== null) flow.accept(start);
  return { flow, calls, outcomes, replaced, leaving };
}

/** Lets the flow reach its next question. */
const settled = () => new Promise((resolve) => setTimeout(resolve, 0));

const shown = (flow: ProjectFlow) => {
  const { project: now, prompt } = flow.snapshot();
  return { project: now, prompt };
};

const kind = (flow: ProjectFlow) => flow.snapshot().prompt?.kind ?? null;

const refusal = (code: string, message: string) =>
  Object.assign(new Error(message), { code });

test("a saved project is replaced without a question", async () => {
  const { flow, calls, outcomes, replaced } = setup(project());
  assert.equal(await flow.open("C:/w/other.sonarithm"), true);
  assert.deepEqual(calls, ["open C:/w/other.sonarithm"]);
  assert.deepEqual(
    outcomes.map((o) => o.kind),
    ["opened"],
  );
  assert.equal(replaced.length, 1);
});

test("f246 the session counts as leaving from the request until it is replaced or stays", async () => {
  const order: string[] = [];
  const { flow, leaving } = setup(project(), {
    open: () => {
      order.push(`asked ${String(leaving.at(-1))}`);
      return Promise.resolve(project({ name: "Other" }));
    },
    create: () => Promise.reject(new Error("No.")),
  });
  await flow.open("C:/w/other.sonarithm");
  assert.deepEqual([order, leaving], [["asked true"], [true, false]]);
  assert.equal(await flow.create(), false);
  assert.deepEqual(leaving, [true, false, true, false]);
  // A cancelled question never got that far.
  const asked = setup(CHANGED);
  const done = asked.flow.create();
  await settled();
  asked.flow.answerUnsaved("cancel");
  await done;
  assert.deepEqual(asked.leaving, []);
});

for (const [name, run] of [
  ["New", (flow: ProjectFlow) => flow.create()],
  ["Open", (flow: ProjectFlow) => flow.open("C:/w/other.sonarithm")],
  ["Open recent", (flow: ProjectFlow) => flow.openRecent(0)],
  ["closing the window", (flow: ProjectFlow) => flow.mayClose()],
] as const) {
  test(`${name} asks about unsaved changes, and Cancel changes nothing`, async () => {
    const { flow, calls, outcomes, replaced } = setup(CHANGED);
    const done = run(flow);
    await settled();
    assert.deepEqual(flow.snapshot().prompt, {
      kind: "unsaved",
      about: "changes",
      draft: false,
    });
    flow.answerUnsaved("cancel");
    assert.equal(await done, false);
    assert.deepEqual([calls, outcomes, replaced], [[], [], []]);
    assert.deepEqual(shown(flow), { project: CHANGED, prompt: null });
  });

  test(`${name} goes on after Save, in that order, and after Don't save`, async () => {
    const saved = setup(CHANGED);
    let done = run(saved.flow);
    await settled();
    saved.flow.answerUnsaved("save");
    assert.equal(await done, true);
    assert.equal(saved.calls[0], "save");
    const given = setup(CHANGED);
    done = run(given.flow);
    await settled();
    given.flow.answerUnsaved("discard");
    assert.equal(await done, true);
    assert.ok(!given.calls.includes("save"));
  });

  test(`${name} stops when the save fails`, async () => {
    const { flow, calls, outcomes } = setup(CHANGED, {
      save: () => Promise.reject(new Error("The disk is full.")),
    });
    const done = run(flow);
    await settled();
    flow.answerUnsaved("save");
    assert.equal(await done, false);
    assert.deepEqual(calls, []);
    assert.deepEqual(outcomes, [
      { kind: "saveFailed", cause: "The disk is full." },
    ]);
  });
}

test("a project the app core has not described is asked about, never assumed saved", async () => {
  const { flow } = setup(null);
  const done = flow.create();
  await settled();
  assert.equal(kind(flow), "unsaved");
  flow.answerUnsaved("cancel");
  assert.equal(await done, false);
});

test("edits the Spec tab has not applied are asked about too", async () => {
  const saved = setup(project(), {}, true);
  const done = saved.flow.create();
  await settled();
  assert.deepEqual(saved.flow.snapshot().prompt, {
    kind: "unsaved",
    about: "draftOnly",
    draft: true,
  });
  saved.flow.answerUnsaved("cancel");
  assert.equal(await done, false);
});

test("saving an unnamed project asks where; cancelling that cancels the whole request", async () => {
  const { flow, calls } = setup(UNNAMED);
  const done = flow.mayClose();
  await settled();
  flow.answerUnsaved("save");
  await settled();
  assert.equal(kind(flow), "saveAs");
  flow.answerSaveAs(null);
  assert.equal(await done, false);
  assert.deepEqual(calls, []);
});

test("an existing file is replaced only when the user says so", async () => {
  const tries: boolean[] = [];
  const { flow, outcomes } = setup(UNNAMED, {
    saveAs: (_path, { overwrite }) => {
      tries.push(overwrite);
      return overwrite
        ? Promise.resolve(project())
        : Promise.reject(refusal("SNR-APP-023", "exists"));
    },
  });
  const request = {
    path: "C:/w/a.sonarithm",
    name: "a.sonarithm",
    embed: true,
    overwrite: false,
  };
  const done = flow.saveAs();
  await settled();
  flow.answerSaveAs(request);
  await settled();
  assert.deepEqual(flow.snapshot().prompt, {
    kind: "replace",
    name: "a.sonarithm",
  });
  // Cancel goes back to the form, with nothing written and nothing said.
  flow.answerReplace(false);
  await settled();
  assert.deepEqual(flow.snapshot().prompt, { kind: "saveAs", failure: null });
  assert.deepEqual([tries, outcomes], [[false], []]);
  flow.answerSaveAs(request);
  await settled();
  flow.answerReplace(true);
  assert.equal(await done, true);
  assert.deepEqual(tries, [false, false, true]);
  assert.deepEqual(
    outcomes.map((o) => o.kind),
    ["saved"],
  );
});

test("a refused Save as keeps the form open with the reason, again for a repeat", async () => {
  const { flow, outcomes } = setup(UNNAMED, {
    saveAs: () => Promise.reject(refusal("SNR-APP-060", "No such folder.")),
  });
  const done = flow.saveAs();
  await settled();
  const request = {
    path: "C:/no/a.sonarithm",
    name: "a.sonarithm",
    embed: true,
    overwrite: false,
  };
  const keys: number[] = [];
  for (let i = 0; i < 2; i += 1) {
    flow.answerSaveAs(request);
    await settled();
    const { prompt } = flow.snapshot();
    assert.ok(prompt?.kind === "saveAs" && prompt.failure !== null);
    assert.equal(prompt.failure.text, "No such folder.");
    keys.push(prompt.failure.key);
  }
  assert.notEqual(keys[0], keys[1]);
  flow.answerSaveAs(null);
  assert.equal(await done, false);
  // The form says it, so the announcer does not say it too.
  assert.deepEqual(outcomes, []);
});

test("without a spec there is nothing to save: it says why, and offers only to discard", async () => {
  const empty = project({
    activeSpec: null,
    unsaved: true,
    unsavedWork: true,
  });
  const saving = setup(empty);
  assert.equal(await saving.flow.save(), false);
  assert.equal(await saving.flow.saveAs(), false);
  assert.deepEqual(
    saving.outcomes.map((o) => o.kind),
    ["noSpec", "noSpec"],
  );
  assert.deepEqual(saving.calls, []);
  const { flow } = setup(empty);
  const done = flow.create();
  await settled();
  const { prompt } = flow.snapshot();
  assert.ok(prompt?.kind === "unsaved" && prompt.about === "noSpec");
  flow.answerUnsaved("discard");
  assert.equal(await done, true);
});

test("a second request while a question is open does nothing", async () => {
  const { flow, calls } = setup(CHANGED);
  const first = flow.create();
  await settled();
  assert.equal(await flow.open("C:/w/other.sonarithm"), false);
  assert.equal(kind(flow), "unsaved", "the first question is still open");
  flow.answerUnsaved("discard");
  flow.answerUnsaved("cancel");
  assert.equal(await first, true);
  assert.deepEqual(calls, ["create"]);
});

test("a project that cannot be opened leaves the session, and says why", async () => {
  const { flow, outcomes, replaced } = setup(project(), {
    open: () => Promise.reject(new Error("`x.sonarithm` is damaged.")),
  });
  assert.equal(await flow.open("C:/w/x.sonarithm"), false);
  assert.deepEqual(replaced, []);
  assert.deepEqual(flow.snapshot().project, project());
  const [outcome] = outcomes;
  assert.ok(outcome);
  assert.deepEqual(outcomeSpeech(t, outcome), {
    text: "The project was not opened. `x.sonarithm` is damaged.",
    assertive: true,
  });
});

test("adr_0033 only the save dialog's own, unchanged name may replace a file", () => {
  assert.deepEqual(saveTarget("C:\\w\\a.sonarithm", "dialog"), {
    path: "C:\\w\\a.sonarithm",
    name: "a.sonarithm",
    overwrite: true,
  });
  // The dialog asked about `a`, not `a.sonarithm`.
  assert.equal(saveTarget("C:\\w\\a", "dialog")?.overwrite, false);
  assert.equal(saveTarget("C:\\w\\a", "dialog")?.path, "C:\\w\\a.sonarithm");
  // Nobody asked about a typed path.
  assert.equal(saveTarget("/w/a.sonarithm", "typed")?.overwrite, false);
  assert.equal(saveTarget("  ", "typed"), null);
});

test("recent projects of one name are told apart by number", () => {
  const list = ["a.sonarithm", "b.sonarithm", "a.sonarithm"].map(
    (name, index) => ({ index, name }),
  );
  assert.deepEqual(recentEntries(t, list), [
    { index: 0, label: "a.sonarithm, 1 of 2" },
    { index: 1, label: "b.sonarithm" },
    { index: 2, label: "a.sonarithm, 2 of 2" },
  ]);
});

test("the title and the state say unsaved changes in words", () => {
  assert.equal(windowTitle(t, project()), "Temperatures - SONARITHM");
  assert.equal(
    windowTitle(t, CHANGED),
    "Temperatures, unsaved changes - SONARITHM",
  );
  assert.equal(windowTitle(t, null), "Untitled project - SONARITHM");
  assert.equal(unsavedText(t, CHANGED), "Unsaved changes");
  assert.equal(unsavedText(t, project()), "Saved");
  // A new project is not "Saved": it is in no file.
  assert.equal(unsavedText(t, project({ fileName: null })), "No changes yet");
});

test("outcomes are said by file name, with what is missing", () => {
  const say = (outcome: Outcome) => outcomeSpeech(t, outcome).text;
  assert.equal(
    say({ kind: "saved", project: project(), draft: false, added: [] }),
    "Temperatures.sonarithm saved.",
  );
  assert.equal(
    say({ kind: "saved", project: project(), draft: true, added: [] }),
    "Temperatures.sonarithm saved, without the edits in the Spec tab that are not applied.",
  );
  const missing = {
    id: "d1",
    name: "a.csv",
    linked: true,
    canLink: true,
    available: false,
  };
  assert.equal(
    say({ kind: "opened", project: project({ datasets: [missing] }) }),
    "Temperatures opened. One linked data file is unavailable.",
  );
});

test("a file that was only opened is no work to lose: nothing is asked", async () => {
  const opened = project({ fileName: null, unsaved: true, activeSpec: null });
  const { flow, calls } = setup(opened);
  assert.equal(await flow.mayClose(), true);
  assert.equal(await flow.create(), true);
  assert.deepEqual(calls, ["create"]);
  assert.equal(unsavedText(t, opened), "No changes yet");
});

test("the question follows what the app core says now, not the last event", async () => {
  const { flow } = setup(project(), {
    current: () => Promise.resolve(CHANGED),
  });
  const done = flow.create();
  await settled();
  assert.equal(kind(flow), "unsaved");
  flow.answerUnsaved("cancel");
  assert.equal(await done, false);
});

const NEW_DATA = project({
  unsaved: true,
  unsavedWork: true,
  embedsData: null,
  needsDataChoice: true,
});

test("rfc_0002_15 Save asks once about new data, and Cancel writes nothing", async () => {
  const { flow, calls, outcomes } = setup(NEW_DATA);
  let done = flow.save();
  await settled();
  assert.deepEqual(flow.snapshot().prompt, { kind: "data" });
  flow.answerData(null);
  assert.equal(await done, false);
  assert.deepEqual([calls, outcomes], [[], []]);
  assert.deepEqual(shown(flow), { project: NEW_DATA, prompt: null });
  done = flow.save();
  await settled();
  flow.answerData(false);
  assert.equal(await done, true);
  assert.deepEqual(calls, ["data false", "save"]);
});

test("rfc_0002_15 data the UI had not heard of is still asked about", async () => {
  let refused = false;
  const { flow, calls } = setup(CHANGED, {
    save: () => {
      calls.push("save");
      if (refused) return Promise.resolve(project());
      refused = true;
      return Promise.reject(refusal("SNR-APP-101", "Choose."));
    },
  });
  const done = flow.save();
  await settled();
  assert.deepEqual(flow.snapshot().prompt, { kind: "data" });
  flow.answerData(true);
  assert.equal(await done, true);
  assert.deepEqual(calls, ["save", "data true", "save"]);
});

test("cancelling the data question cancels closing the window too", async () => {
  const { flow, calls } = setup(NEW_DATA);
  const done = flow.mayClose();
  await settled();
  flow.answerUnsaved("save");
  await settled();
  flow.answerData(null);
  assert.equal(await done, false);
  assert.deepEqual(calls, []);
});

test("closing is acknowledged at once, and an open question stays in front", async () => {
  const { flow, outcomes } = setup(CHANGED);
  let acknowledged = 0;
  const acknowledge = () => {
    acknowledged += 1;
  };
  const first = flow.mayClose(acknowledge);
  assert.equal(acknowledged, 1, "before anything is asked");
  await settled();
  // The user presses the close button again.
  assert.equal(await flow.mayClose(acknowledge), false);
  assert.equal(acknowledged, 2, "the host never takes the page for a hung one");
  assert.deepEqual(outcomes, [{ kind: "answerFirst" }]);
  flow.answerUnsaved("discard");
  assert.equal(await first, true);
});

test("closing waits for a save, unacknowledged, so one that hangs cannot trap the user", async () => {
  let finish: (saved: ProjectSummary) => void = () => undefined;
  const { flow } = setup(CHANGED, {
    save: () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
    current: () => Promise.reject(new Error("No answer.")),
  });
  const saving = flow.save();
  await settled();
  let acknowledged = false;
  const closing = flow.mayClose(() => {
    acknowledged = true;
  });
  await settled();
  assert.equal(acknowledged, false);
  finish(project());
  assert.equal(await saving, true);
  assert.equal(await closing, true, "saved, so there is nothing to ask");
  assert.equal(acknowledged, true);
});

test("recovered work replaces the session only after the question, and says to save it", async () => {
  const { flow, calls, outcomes, replaced } = setup(CHANGED);
  let done = flow.recover(3);
  await settled();
  flow.answerUnsaved("cancel");
  assert.equal(await done, false);
  assert.deepEqual([calls, outcomes, replaced], [[], [], []]);
  done = flow.recover(3);
  await settled();
  flow.answerUnsaved("discard");
  assert.equal(await done, true);
  assert.deepEqual(calls, ["recover 3"]);
  assert.equal(replaced.length, 1);
  const [outcome] = outcomes;
  assert.ok(outcome);
  assert.equal(
    outcomeSpeech(t, outcome).text,
    "The work is recovered. Save it to keep it.",
  );
});

test("a dialog that opens a project shows the failure itself, so it is said once", async () => {
  const { flow, outcomes } = setup(project(), {
    open: () => Promise.reject(new Error("`x.sonarithm` is damaged.")),
  });
  const causes: string[] = [];
  assert.equal(
    await flow.open("C:/w/x.sonarithm", (cause) => causes.push(cause)),
    false,
  );
  assert.deepEqual(causes, ["`x.sonarithm` is damaged."]);
  assert.deepEqual(outcomes, []);
});

const note = (code: string, message: string) => ({
  severity: "warning",
  code,
  rules: [],
  message,
  pointer: null,
});

test("a save names the file it could not link to", () => {
  const saved = project({
    diagnostics: [note("SNR-APP-034", "No link to `a.csv`.")],
  });
  // Polite, and an error: it is spoken with speech off too (keyboard §5.5).
  assert.deepEqual(
    outcomeSpeech(t, {
      kind: "saved",
      project: saved,
      draft: false,
      added: [],
    }),
    {
      text: "Temperatures.sonarithm saved. No link to `a.csv`.",
      assertive: false,
      error: true,
    },
  );
  assert.equal(
    outcomeSpeech(t, {
      kind: "saved",
      project: project(),
      draft: false,
      added: [],
    }).error,
    undefined,
  );
});

test("a note about unavailable data goes once it is relinked", () => {
  const data = (available: boolean) => ({
    id: "d1",
    name: "a.csv",
    linked: true,
    canLink: true,
    available,
  });
  const diagnostics = [
    note("SNR-APP-034", "The linked data `a.csv` has changed."),
    note("SNR-APP-035", "Parts are unknown."),
  ];
  const codes = (available: boolean) =>
    projectNotes(project({ diagnostics, datasets: [data(available)] })).map(
      ({ code }) => code,
    );
  assert.deepEqual(codes(false), ["SNR-APP-034", "SNR-APP-035"]);
  assert.deepEqual(codes(true), ["SNR-APP-035"]);
});

test("b05_t09 a note names a file without the app core's backticks", () => {
  assert.equal(
    plainMessage("The linked data `a b.csv` has changed. See `c.csv`."),
    "The linked data a b.csv has changed. See c.csv.",
  );
  assert.equal(plainMessage("One ` alone stays."), "One ` alone stays.");
});

test("c04_t04 only a save as another file moves the project", async () => {
  const { flow, calls } = setup(CHANGED);
  assert.equal(await flow.save(), true);
  assert.ok(!calls.includes("moved"));
  const done = flow.saveAs();
  await settled();
  flow.answerSaveAs({
    path: "C:/w/b.sonarithm",
    overwrite: false,
    name: "b.sonarithm",
    embed: true,
  });
  assert.equal(await done, true);
  assert.equal(calls.at(-1), "moved");
});

test("b05_t09 a project is called by the file that is open", () => {
  const copied = project({ name: "Old", fileName: "Copy of Old.sonarithm" });
  assert.equal(windowTitle(t, copied), "Copy of Old - SONARITHM");
  const recovered = project({ name: "Rainfall", fileName: null });
  assert.equal(windowTitle(t, recovered), "Rainfall - SONARITHM");
});

test("b07_t01_the_tutorial_asks_about_unsaved_work_first", async () => {
  const { flow, calls, outcomes } = setup(CHANGED);
  const cancelled = flow.tutorial("year");
  await settled();
  assert.equal(kind(flow), "unsaved");
  flow.answerUnsaved("cancel");
  assert.equal(await cancelled, false);
  assert.deepEqual(calls, []);
  const opened = flow.tutorial("year");
  await settled();
  flow.answerUnsaved("discard");
  assert.equal(await opened, true);
  assert.deepEqual(calls, ["tutorial"]);
  // The tutorial says its own step, so the project's opening says nothing.
  assert.deepEqual(outcomes, []);
  // It is not the person's work, so nothing asks about it.
  assert.equal(await flow.create(), true);
});
