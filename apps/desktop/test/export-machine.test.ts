// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The export machine (B05-T05; 09 §3): model-based. Every sequence of events up to six long,
// from the start, is walked with XState's pure transition function, and invariants hold in
// every state reached.
import assert from "node:assert/strict";
import { test } from "node:test";

import type { JobInfo } from "@sonarithm/ipc";
import type { SnapshotFrom } from "xstate";
import { initialTransition, transition } from "xstate";

import type { ExportEvent } from "../src/export/machine.ts";
import { exportMachine } from "../src/export/machine.ts";

type Snapshot = SnapshotFrom<typeof exportMachine>;

const OWN = 7;
const OTHER = 8;

function job(id: number, state: JobInfo["state"]): JobInfo {
  return {
    id,
    kind: "export",
    state,
    progress: state === "finished" ? 1 : 0.5,
    export:
      state === "finished"
        ? {
            audio: "temps.wav",
            manifest: "temps.render.json",
            cues: "temps.cues.vtt",
            durationS: 91,
            sampleRate: 48000,
            integratedLufs: -16.1,
            truePeakDbtp: -1.2,
            diagnostics: [],
          }
        : null,
    error:
      state === "failed"
        ? {
            code: "SNR-APP-020",
            message: "The folder is not writable.",
            hint: null,
            pointer: null,
          }
        : null,
  };
}

/** Every event the dialog and the app core can send, with a foreign job's events too. */
const EVENTS: readonly ExportEvent[] = [
  { type: "choose" },
  {
    type: "chosen",
    file: { path: "C:/x/temps.wav", name: "temps.wav", appended: true },
  },
  { type: "dismissed" },
  { type: "options", options: { format: "flac" } },
  { type: "options", options: { cues: false } },
  { type: "export" },
  { type: "started", job: OWN },
  {
    type: "refused",
    error: {
      code: "SNR-APP-021",
      message: "No Score.",
      hint: null,
      pointer: null,
    },
  },
  { type: "progress", job: OWN, progress: 0.4 },
  { type: "progress", job: OTHER, progress: 0.9 },
  { type: "done", job: job(OWN, "finished") },
  { type: "done", job: job(OWN, "failed") },
  { type: "done", job: job(OWN, "cancelled") },
  { type: "done", job: job(OTHER, "finished") },
  {
    type: "refused",
    error: {
      code: "SNR-APP-023",
      message: "temps.wav already exists.",
      hint: null,
      pointer: null,
    },
  },
  { type: "cancel" },
  { type: "again" },
  { type: "replace" },
  { type: "keep" },
];

const state = (s: Snapshot): string => s.value;
const start = (): Snapshot => initialTransition(exportMachine)[0];
const step = (s: Snapshot, event: ExportEvent): Snapshot =>
  transition(exportMachine, s, event)[0];

/** Walks every event sequence up to `depth` long; calls `check` on each transition. */
function walk(
  depth: number,
  check: (before: Snapshot, event: ExportEvent, after: Snapshot) => void,
): number {
  let frontier: Snapshot[] = [start()];
  let transitions = 0;
  for (let level = 0; level < depth; level += 1) {
    const next: Snapshot[] = [];
    const seen = new Set<string>();
    for (const before of frontier) {
      for (const event of EVENTS) {
        const after = step(before, event);
        check(before, event, after);
        transitions += 1;
        const key = `${state(after)} ${JSON.stringify(after.context)}`;
        if (!seen.has(key)) {
          seen.add(key);
          next.push(after);
        }
      }
    }
    frontier = next;
  }
  return transitions;
}

test("b05_t05 the export machine keeps its invariants on every path (model-based)", () => {
  const reached = new Set<string>();
  const transitions = walk(6, (before, event, after) => {
    reached.add(state(after));
    const from = state(before);
    const to = state(after);
    // Another job's events never move it or change its progress.
    if (
      (event.type === "progress" && event.job === OTHER) ||
      (event.type === "done" && event.job.id === OTHER)
    ) {
      assert.equal(to, from);
      assert.equal(after.context.progress, before.context.progress);
    }
    // It finishes only on its own job's `done`.
    if (to === "finished" && from !== "finished") {
      assert.equal(event.type, "done");
      assert.equal(event.job.id, before.context.job);
      assert.ok(after.context.result !== null);
    }
    // Exporting needs a chosen file.
    if (to === "starting") assert.ok(after.context.file !== null);
    // A failure always keeps a reason to say.
    if (to === "failed") assert.ok(after.context.error !== null);
    // It asks about replacing a file only when the app core refused to replace it, and the
    // answer either starts again or goes back to the form, with the file kept.
    if (to === "confirming" && from !== "confirming") {
      assert.equal(from, "starting");
      assert.ok(event.type === "refused" && event.error.code === "SNR-APP-023");
    }
    if (from === "confirming" && to !== "confirming") {
      assert.ok(event.type === "replace" || event.type === "keep");
      assert.equal(to, event.type === "replace" ? "starting" : "ready");
      assert.equal(after.context.file, before.context.file);
    }
    // Running always has its job.
    if (to === "running" || to === "cancelling")
      assert.ok(after.context.job !== null);
    // A dismissed save dialog never loses a chosen file.
    if (event.type === "dismissed" && from === "choosing") {
      assert.equal(after.context.file, before.context.file);
      assert.equal(to, before.context.file === null ? "idle" : "ready");
    }
    // A new format clears a file chosen for the old one.
    if (
      event.type === "options" &&
      event.options.format !== undefined &&
      event.options.format !== before.context.options.format
    ) {
      if (from === "idle" || from === "ready")
        assert.equal(after.context.file, null);
    }
  });
  // Distinct states are expanded once, so the walk stays small while covering every path.
  assert.ok(transitions > 1_000, String(transitions));
  for (const name of [
    "idle",
    "choosing",
    "ready",
    "starting",
    "running",
    "cancelling",
    "finished",
    "failed",
    "cancelled",
    "confirming",
  ]) {
    assert.ok(reached.has(name), `never reached ${name}`);
  }
});

test("b05_t05 cancel reaches cancelled, or finished when the job beat it", () => {
  let s = start();
  for (const event of [
    { type: "choose" },
    {
      type: "chosen",
      file: { path: "C:/x/a.wav", name: "a.wav", appended: false },
    },
    { type: "export" },
    { type: "started", job: OWN },
    { type: "cancel" },
  ] as const) {
    s = step(s, event);
  }
  assert.equal(state(s), "cancelling");
  assert.equal(
    state(
      step(s, {
        type: "done",
        job: job(OWN, "cancelled"),
      }),
    ),
    "cancelled",
  );
  assert.equal(
    state(
      step(s, {
        type: "done",
        job: job(OWN, "finished"),
      }),
    ),
    "finished",
  );
});

test("b05_t05 a dismissed save dialog leaves everything as it was", () => {
  let s = start();
  s = step(s, { type: "choose" });
  s = step(s, { type: "dismissed" });
  assert.equal(state(s), "idle");
  assert.equal(s.context.file, null);
  assert.equal(s.context.error, null);
});

test("the suggested file name drops the dataset's extension", async () => {
  const { suggestedStem } = await import("../src/export/useExport.ts");
  assert.equal(suggestedStem("rain.csv"), "rain");
  assert.equal(suggestedStem("sales.2024.xlsx"), "sales.2024");
  assert.equal(suggestedStem("temperatures"), "temperatures");
  assert.equal(suggestedStem(".csv"), ".csv");
});
