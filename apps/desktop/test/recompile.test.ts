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
      (result) => done.push(result),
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
  const say = (next: CompileReport, loaded = true) =>
    recompileSpeech(t, { kind: "compiled", report: next, before }, loaded);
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
    recompileSpeech(t, { kind: "failed", error }, true)?.text ?? "",
    /still have the old values\. No answer\.$/,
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
      (result) => {
        assert.ok(result.kind === "compiled");
        said.push(newWarnings(result.before, result.report).length);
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
