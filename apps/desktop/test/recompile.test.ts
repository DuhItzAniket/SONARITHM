// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// A chart's corrections compile the applied spec again (F-246; ADR-0017 "Chart points and
// edits"): once per burst, never a late result over a newer one, quiet when it succeeds.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { mock, test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";
import type { CompileReport, DiagnosticInfo } from "@sonarithm/ipc";
import { connect, createMockTransport } from "@sonarithm/ipc";

import {
  CORRECTIONS_QUIET_MS,
  Recompiler,
  newWarnings,
  readsDataset,
  recompileSpeech,
  specRecompiler,
} from "../src/spec/recompile.ts";
import type { Situation } from "../src/spec/recompile.ts";
import type { Recompiled } from "../src/spec/store.ts";
import { SpecStore } from "../src/spec/store.ts";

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

const note = (
  severity: string,
  code: string,
  message = "Something.",
  pointer: string | null = null,
): DiagnosticInfo => ({ severity, code, rules: [], message, pointer });

const report = (
  ok: boolean,
  diagnostics: readonly DiagnosticInfo[] = [],
): CompileReport => ({
  ok,
  diagnostics: [...diagnostics],
  counts: { errors: 0, warnings: 0, info: 0 },
  score: null,
});

/** Nothing plays, nothing is monitored, and the session stays. */
const IDLE: Situation = {
  playing: () => false,
  monitoring: () => false,
  leaving: () => false,
};

/** A recompiler over a store whose compiles succeed at once, in a situation tests change. */
function scene() {
  const now = { playing: false, monitoring: false, leaving: false };
  const said: string[] = [];
  const count = { compiles: 0 };
  const own = specRecompiler(
    {
      compileAgain: () => {
        count.compiles += 1;
        // As the app core: a new Score pauses playback.
        now.playing = false;
        return Promise.resolve({
          kind: "compiled",
          report: report(true),
          before: null,
        });
      },
    },
    {
      playing: () => now.playing,
      monitoring: () => now.monitoring,
      leaving: () => now.leaving,
    },
    (news) => {
      const speech = recompileSpeech(t, news, true);
      if (speech !== null) {
        assert.equal(speech.assertive, false);
        said.push(speech.text);
      }
    },
  );
  const rest = async () => {
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await settled();
  };
  return { now, said, count, own, rest };
}

const HELD =
  "Corrections are kept and will be heard after live monitoring stops.";
const PAUSED = "Playback paused to use the corrected values.";

/** Lets promises settle under mocked timers. */
const settled = async () => {
  for (let i = 0; i < 10; i += 1) await Promise.resolve();
};

test("f246 a burst of corrections compiles once, at its end", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    let compiles = 0;
    const done: number[] = [];
    const own = new Recompiler(
      () => Promise.resolve(++compiles),
      (n) => done.push(n),
    );
    // A held key: the usual half second before it repeats, then many a second.
    own.request();
    mock.timers.tick(500);
    for (let i = 0; i < 20; i += 1) {
      own.request();
      mock.timers.tick(33);
    }
    await settled();
    assert.equal(compiles, 0);
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await settled();
    assert.equal(compiles, 1);
    assert.deepEqual(done, [1]);
  } finally {
    mock.timers.reset();
  }
});

test("f246 play runs the waiting compile now, and only once", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    let compiles = 0;
    const own = new Recompiler(
      () => Promise.resolve(++compiles),
      () => undefined,
    );
    await own.settle();
    assert.equal(compiles, 0, "nothing was waiting");
    own.request();
    await own.settle();
    assert.equal(compiles, 1);
    mock.timers.tick(10 * CORRECTIONS_QUIET_MS);
    await settled();
    assert.equal(compiles, 1);
  } finally {
    mock.timers.reset();
  }
});

test("f246 a result that something newer replaces is not reported, and compiles never overlap", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const answers: ((value: string) => void)[] = [];
    const done: string[] = [];
    const own = new Recompiler<string>(
      () => new Promise((resolve) => answers.push(resolve)),
      (result, replaced) => {
        if (!replaced) done.push(result);
      },
    );
    own.request();
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await settled();
    assert.equal(answers.length, 1);
    own.request();
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await settled();
    assert.equal(answers.length, 1, "the second waits for the first");
    answers[0]?.("old");
    await settled();
    assert.equal(answers.length, 2);
    answers[1]?.("new");
    await settled();
    assert.deepEqual(done, ["new"]);

    // A new project: neither the waiting compile nor its result.
    own.request();
    own.cancel();
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await settled();
    assert.equal(answers.length, 2);
  } finally {
    mock.timers.reset();
  }
});

test("f246 only a spec that reads the corrected dataset is compiled again", () => {
  const reads = (source: unknown) =>
    readsDataset(JSON.stringify({ data: { source } }), "d1");
  assert.equal(reads({ kind: "dataset", id: "d1" }), true);
  assert.equal(reads({ kind: "dataset", id: "d2" }), false);
  assert.equal(reads({ kind: "function", id: "d1" }), false);
  assert.equal(readsDataset(null, "d1"), false);
  for (const text of ["", "{", "null", "[]", "{}", '{"data":null}']) {
    assert.equal(readsDataset(text, "d1"), false, text);
  }
});

test("f246 success is silent, new warnings and failures are said", () => {
  const old = note("warning", "SNR-ENG-106", "3 ticks left out.");
  const before = report(true, [old]);
  const say = (next: CompileReport, loaded = true, paused = false) =>
    recompileSpeech(
      t,
      {
        kind: "done",
        cause: "corrections",
        result: { kind: "compiled", report: next, before },
        paused,
      },
      loaded,
    );
  // The same warning in other words (a count that changed) is not new.
  assert.equal(
    say(report(true, [note("warning", "SNR-ENG-106", "4 ticks left out.")])),
    null,
  );
  assert.equal(say(report(true, [note("info", "SNR-SPEC-080")])), null);
  assert.deepEqual(
    say(report(true, [old, note("warning", "SNR-ENG-044", "Clipped.")])),
    {
      text: "Compiled with the corrected chart: 1 new warning. SNR-ENG-044: Clipped.",
      assertive: false,
    },
  );
  const failed = report(false, [
    old,
    note("error", "SNR-SPEC-032", "Not log."),
  ]);
  assert.deepEqual(say(failed), {
    text: "The corrections are kept, but the spec could not be compiled with them. Playback and exports still have the old values. SNR-SPEC-032: Not log.",
    assertive: true,
  });
  assert.match(say(failed, false)?.text ?? "", /There is nothing to play yet/);
  const error = { code: "X", message: "No answer.", hint: null, pointer: null };
  assert.match(
    recompileSpeech(
      t,
      {
        kind: "done",
        cause: "corrections",
        result: { kind: "failed", error },
        paused: false,
      },
      true,
    )?.text ?? "",
    /still have the old values\. No answer\.$/,
  );
  // A pause is said politely, in one announcement with any new warning.
  assert.deepEqual(say(before, true, true), {
    text: "Playback paused to use the corrected values.",
    assertive: false,
  });
  assert.deepEqual(
    say(
      report(true, [old, note("warning", "SNR-ENG-044", "Clipped.")]),
      true,
      true,
    ),
    {
      text: "Playback paused to use the corrected values. Compiled with the corrected chart: 1 new warning. SNR-ENG-044: Clipped.",
      assertive: false,
    },
  );
  assert.deepEqual(
    recompileSpeech(t, { kind: "held", cause: "corrections" }, true),
    {
      text: "Corrections are kept and will be heard after live monitoring stops.",
      assertive: false,
    },
  );
  // A second one of a kind at one place is new.
  assert.equal(newWarnings(before, report(true, [old, old])).length, 1);
  assert.equal(newWarnings(null, before).length, 1);
});

test("f246 a new warning whose compile is replaced before it is said is still said", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const clean = report(true);
    const warned = report(true, [note("warning", "SNR-ENG-044")]);
    // As the store: each successful compile is the one before the next.
    const answers: ((value: Recompiled) => void)[] = [];
    const said: number[] = [];
    const own = specRecompiler(
      {
        compileAgain: () => new Promise((resolve) => answers.push(resolve)),
      },
      IDLE,
      (news) => {
        assert.ok(news.kind === "done" && news.result.kind === "compiled");
        const { before, report: next } = news.result;
        said.push(newWarnings(before, next).length);
      },
    );
    own.request();
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await settled();
    own.request();
    answers[0]?.({ kind: "compiled", report: warned, before: clean });
    await settled();
    assert.deepEqual(said, [], "a newer correction has come");
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await settled();
    answers[1]?.({ kind: "compiled", report: warned, before: warned });
    await settled();
    assert.deepEqual(said, [1]);
    // Said once: the next compile with it is silent.
    own.request();
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await settled();
    answers[2]?.({ kind: "compiled", report: warned, before: warned });
    await settled();
    assert.deepEqual(said, [1, 0]);
  } finally {
    mock.timers.reset();
  }
});

test("f246 a late compile never replaces a newer one's diagnostics", async () => {
  const answers: ((value: CompileReport) => void)[] = [];
  const store = new SpecStore(
    await connect(
      createMockTransport({
        spec_get: () => ({ reply: "spec", text: "{}", undoToken: null }),
        compile: async () => ({
          reply: "compile" as const,
          ...(await new Promise<CompileReport>((resolve) => {
            answers.push(resolve);
          })),
        }),
      }),
    ),
  );
  await store.refresh();
  const first = store.compileAgain();
  const second = store.compileAgain();
  while (answers.length < 2) await new Promise((r) => setTimeout(r, 1));
  answers[1]?.(report(true, [note("info", "NEW")]));
  await second;
  answers[0]?.(report(true, [note("info", "OLD")]));
  await first;
  assert.deepEqual(
    store.snapshot().checked?.diagnostics.map((d) => d.code),
    ["NEW"],
  );
});

test("f246 corrections during live monitoring wait, said once, and compile once after it", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const { now, said, count, own, rest } = scene();
    now.monitoring = true;
    for (let i = 0; i < 3; i += 1) {
      own.request();
      own.request();
      await rest();
    }
    assert.equal(count.compiles, 0);
    assert.deepEqual(said, [HELD]);
    // Play resumes the monitoring; it must not end it.
    await own.settle();
    own.request();
    await own.settle();
    assert.equal(count.compiles, 0);
    // Nothing changes until it ends.
    own.resume();
    await rest();
    assert.equal(count.compiles, 0);
    assert.deepEqual(said, [HELD]);
    now.monitoring = false;
    own.resume();
    await rest();
    await rest();
    assert.equal(count.compiles, 1);
    assert.deepEqual(said, [HELD]);
    // Ended again without corrections: nothing.
    own.resume();
    await rest();
    assert.equal(count.compiles, 1);
    // The next monitoring says it anew.
    now.monitoring = true;
    own.request();
    await rest();
    assert.deepEqual(said, [HELD, HELD]);
  } finally {
    mock.timers.reset();
  }
});

test("f246 play after live monitoring ends runs the compile that waited", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const { now, count, own, rest } = scene();
    now.monitoring = true;
    own.request();
    await rest();
    now.monitoring = false;
    own.resume();
    await own.settle();
    assert.equal(count.compiles, 1);
  } finally {
    mock.timers.reset();
  }
});

test("f246 nothing compiles while the session is replaced or closed", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const { now, said, count, own, rest } = scene();
    now.monitoring = true;
    own.request();
    await rest();
    // The app core ends the monitoring before the UI hears of the other project.
    now.leaving = true;
    now.monitoring = false;
    own.resume();
    await rest();
    assert.equal(count.compiles, 0);
    own.cancel();
    now.leaving = false;
    own.resume();
    await rest();
    assert.equal(count.compiles, 0, "another project: never compiled");

    // A project that could not be opened leaves the session, so its compile goes on.
    now.leaving = true;
    own.request();
    await rest();
    assert.equal(count.compiles, 0);
    now.leaving = false;
    own.resume();
    await rest();
    assert.equal(count.compiles, 1);
    assert.deepEqual(said, [HELD]);
  } finally {
    mock.timers.reset();
  }
});

test("f246 a pause is said once per burst, and only when playback played", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const { now, said, own, rest } = scene();
    own.request();
    await rest();
    assert.deepEqual(said, [], "nothing played");
    now.playing = true;
    own.request();
    own.request();
    await rest();
    own.request();
    await rest();
    assert.deepEqual(said, [PAUSED]);
  } finally {
    mock.timers.reset();
  }
});

test("f246 a pause is said though a newer correction replaced its compile, and a failure pauses nothing", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const answers: ((value: Recompiled) => void)[] = [];
    const kinds: string[] = [];
    let playing = true;
    const own = specRecompiler(
      { compileAgain: () => new Promise((resolve) => answers.push(resolve)) },
      { ...IDLE, playing: () => playing },
      (news) =>
        kinds.push(
          news.kind === "done" ? `done ${String(news.paused)}` : news.kind,
        ),
    );
    const rest = async () => {
      mock.timers.tick(CORRECTIONS_QUIET_MS);
      await settled();
    };
    own.request();
    await rest();
    answers[0]?.({ kind: "compiled", report: report(false), before: null });
    await settled();
    assert.deepEqual(kinds, ["done false"], "the old Score still plays");
    own.request();
    await rest();
    own.request();
    playing = false;
    answers[1]?.({ kind: "compiled", report: report(true), before: null });
    await settled();
    assert.deepEqual(kinds, ["done false", "paused"]);
    await rest();
    answers[2]?.({ kind: "compiled", report: report(true), before: null });
    await settled();
    assert.deepEqual(kinds, ["done false", "paused", "done false"]);
  } finally {
    mock.timers.reset();
  }
});

for (const superseded of [false, true]) {
  test(`f246 another project's first correction repeats no warning (${superseded ? "a replaced" : "a running"} compile dropped)`, async () => {
    mock.timers.enable({ apis: ["setTimeout"] });
    try {
      const clipped = note("warning", "SNR-ENG-044", "Clipped.");
      const answers: ((value: Recompiled) => void)[] = [];
      const said: (string | null)[] = [];
      const own = specRecompiler(
        { compileAgain: () => new Promise((resolve) => answers.push(resolve)) },
        IDLE,
        (news) => said.push(recompileSpeech(t, news, true)?.text ?? null),
      );
      const rest = async () => {
        mock.timers.tick(CORRECTIONS_QUIET_MS);
        await settled();
      };
      const old: Recompiled = {
        kind: "compiled",
        report: report(true),
        before: report(true),
      };
      own.request();
      await rest();
      if (superseded) {
        own.request();
        answers[0]?.(old);
        await settled();
        own.cancel();
      } else {
        own.cancel();
        answers[0]?.(old);
        await settled();
      }
      assert.deepEqual(said, []);

      // The new project opened with this warning, so it is not new.
      own.request();
      await rest();
      answers[1]?.({
        kind: "compiled",
        report: report(true, [clipped]),
        before: report(true, [clipped]),
      });
      await settled();
      assert.deepEqual(said, [null]);
    } finally {
      mock.timers.reset();
    }
  });
}

test("f246 another project says anew that its corrections wait", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const { now, said, own, rest } = scene();
    now.monitoring = true;
    own.request();
    await rest();
    own.cancel();
    own.request();
    await rest();
    assert.deepEqual(said, [HELD, HELD]);
  } finally {
    mock.timers.reset();
  }
});

test("f246 the last project's late compile is not the new project's report", async () => {
  const answers: ((value: CompileReport) => void)[] = [];
  let text: string | null = "{}";
  const store = new SpecStore(
    await connect(
      createMockTransport({
        spec_get: () => ({ reply: "spec", text, undoToken: null }),
        compile: async () => ({
          reply: "compile" as const,
          ...(await new Promise<CompileReport>((resolve) => {
            answers.push(resolve);
          })),
        }),
      }),
    ),
  );
  const asked = async (count: number) => {
    while (answers.length < count) await new Promise((r) => setTimeout(r, 1));
  };
  await store.refresh();
  const old = store.compileAgain();
  await asked(1);
  // The new project has no spec yet, so nothing of its own is compiled on opening.
  text = null;
  await store.reload();
  answers[0]?.(report(true, [note("warning", "OLD")]));
  await old;
  text = "{}";
  await store.refresh();
  const first = store.compileAgain();
  await asked(2);
  answers[1]?.(report(true));
  const result = await first;
  assert.ok(result?.kind === "compiled");
  assert.equal(result.before, null);
});

test("f246 a compile after a relink or a save waits for live monitoring too, in its own words", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const { now, said, count, own, rest } = scene();
    now.monitoring = true;
    own.request("change");
    await rest();
    assert.equal(count.compiles, 0);
    assert.deepEqual(said, [
      "The change is kept and will be heard after live monitoring stops.",
    ]);
    now.monitoring = false;
    own.resume();
    await rest();
    assert.equal(count.compiles, 1);
    now.playing = true;
    own.request("change");
    await rest();
    assert.equal(said.at(-1), "Playback paused to use the change.");
    // A correction in the same burst: it is about the corrections.
    now.playing = true;
    own.request();
    own.request("change");
    await rest();
    assert.equal(said.at(-1), PAUSED);
    // And only that burst.
    now.playing = true;
    own.request("change");
    await rest();
    assert.equal(said.at(-1), "Playback paused to use the change.");
  } finally {
    mock.timers.reset();
  }
});

test("a compile that was dropped can be asked for again, for what it was due for", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    let compiles = 0;
    const own = specRecompiler(
      {
        compileAgain: () => {
          compiles += 1;
          return Promise.resolve({
            kind: "compiled" as const,
            report: report(true),
            before: null,
          });
        },
      },
      IDLE,
      () => undefined,
    );
    // Nothing was due, so nothing is asked for.
    own.drop()();
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await own.settle();
    assert.equal(compiles, 0);

    own.request();
    const again = own.drop();
    mock.timers.tick(CORRECTIONS_QUIET_MS);
    await own.settle();
    assert.equal(compiles, 0);
    again();
    await own.settle();
    assert.equal(compiles, 1);
  } finally {
    mock.timers.reset();
  }
});
