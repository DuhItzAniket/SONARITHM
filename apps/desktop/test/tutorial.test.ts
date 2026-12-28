// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The tutorial's steps (B07-T01; ADR-0017 "The tutorial"): done by what happened, stored
// without how the person did, and quiet about data of their own.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import { createLocalizer } from "@sonarithm/i18n";
import type { TutorialSettings } from "@sonarithm/ipc";

import { DEFAULT_KEYMAP } from "../src/commands/keymap.ts";
import { CommandRegistry } from "../src/commands/registry.ts";
import { stepVolume } from "../src/transport/volume.ts";
import type { TutorialSpeech } from "../src/tutorial/flow.ts";
import { stepFrom, STEPS, TutorialFlow } from "../src/tutorial/flow.ts";
import { speechText, stepText } from "../src/tutorial/texts.ts";

const locales = new URL(
  "../../../crates/sonarithm-i18n/locales/en-US/",
  import.meta.url,
);
const t = createLocalizer(
  "en-US",
  readdirSync(locales)
    .filter((name) => name.endsWith(".ftl"))
    .map((name) => readFileSync(new URL(name, locales), "utf8")),
);

function setup(opens = true) {
  const said: TutorialSpeech[] = [];
  const saved: TutorialSettings[] = [];
  const flow = new TutorialFlow({
    open: () => Promise.resolve(opens),
    save: (tutorial) => saved.push(tutorial),
    say: (speech) => said.push(speech),
  });
  flow.load({ state: "new", step: null });
  const kinds = () =>
    said.map((speech) =>
      speech.kind === "step" ? `step ${speech.step}` : speech.kind,
    );
  return { flow, said, saved, kinds };
}

test("b07_t01_the_first_step_is_done_when_the_person_says_so", async () => {
  const { flow, saved, kinds } = setup();
  assert.equal(await flow.start(), true);
  assert.deepEqual(saved, [{ state: "running", step: "level" }]);
  // What follows the first playback is said once, however often it is played.
  for (let i = 0; i < 2; i += 1) {
    flow.transport(true);
    flow.finished();
    flow.transport(false);
    flow.stopped();
  }
  assert.deepEqual(kinds(), ["step level", "levelHint"]);
  assert.equal(flow.snapshot().step, "level");
  flow.done();
  assert.equal(flow.snapshot().step, "startStop");
});

test("b07_t01_start_and_stop_needs_both_and_no_race_with_the_end", async () => {
  const { flow, kinds } = setup();
  await flow.start();
  flow.done();
  // Stop all audio before anything was played is no answer.
  flow.silenced();
  assert.equal(flow.snapshot().step, "startStop");
  // Data that ends by itself was not stopped; Stop all audio still counts after it.
  flow.transport(true);
  flow.finished();
  flow.transport(false);
  flow.stopped();
  assert.equal(flow.snapshot().step, "startStop");
  flow.silenced();
  assert.equal(flow.snapshot().step, "yourData");
  // The stop that ended the step does not end the next one.
  flow.silenced();
  flow.stopped();
  assert.equal(flow.snapshot().step, "yourData");
  flow.back();
  flow.transport(true);
  flow.transport(false);
  flow.stopped();
  assert.equal(flow.snapshot().step, "yourData");
  assert.deepEqual(kinds().slice(-3), [
    "step yourData",
    "step startStop",
    "step yourData",
  ]);
});

test("b07_t01_a_cancelled_question_changes_nothing", async () => {
  const { flow, saved, said } = setup(false);
  assert.equal(await flow.start(), false);
  assert.deepEqual([saved, said], [[], []]);
  assert.equal(flow.snapshot().step, null);
});

test("b07_t01_other_data_makes_it_wait_and_that_is_said_once", async () => {
  const { flow, kinds } = setup();
  await flow.start();
  flow.data(true, false);
  flow.data(false, false);
  flow.data(false, false);
  assert.equal(flow.snapshot().waiting, true);
  assert.deepEqual(kinds(), ["step level", "waiting"]);
  // Somebody else's sound does no step.
  flow.transport(true);
  flow.transport(false);
  assert.equal(kinds().length, 2);
  await flow.resume();
  assert.equal(flow.snapshot().waiting, false);
  assert.equal(flow.snapshot().step, "level");
  // The app core has said it when the data became the person's own.
  flow.data(false, true);
  assert.equal(kinds().filter((kind) => kind === "waiting").length, 1);
});

test("b07_t01_opening_a_file_is_what_the_last_step_is_about", async () => {
  const { flow, saved, kinds } = setup();
  flow.load({ state: "new", step: null });
  await flow.start();
  flow.skip();
  flow.skip();
  flow.data(false, false);
  assert.deepEqual(kinds().at(-1), "step yourData");
  flow.skip();
  assert.deepEqual(saved.at(-1), { state: "finished", step: null });
  assert.equal(kinds().at(-1), "finished");
});

test("b07_t01_end_for_now_keeps_the_step_and_only_the_step", async () => {
  const { flow, saved } = setup();
  await flow.start();
  flow.done();
  flow.end();
  assert.deepEqual(saved.at(-1), { state: "ended", step: "startStop" });
  for (const stored of saved) {
    assert.deepEqual(Object.keys(stored).sort(), ["state", "step"]);
  }
  await flow.resume();
  assert.equal(flow.snapshot().step, "startStop");
});

test("b07_t01_a_step_of_another_version_leads_to_the_next_one_there_is", () => {
  assert.equal(stepFrom(null), "level");
  assert.equal(stepFrom("startStop"), "startStop");
  assert.equal(stepFrom("readValue"), "yourData");
});

test("b07_t01_every_step_has_its_words_and_the_persons_own_keys", () => {
  const words = (keymap: Record<string, string>) => {
    const registry = new CommandRegistry(DEFAULT_KEYMAP, "windows");
    registry.configure(keymap, true);
    return (speech: TutorialSpeech) => speechText(t, registry, speech, true);
  };
  const say = words({});
  assert.equal(
    say({ kind: "step", step: "level", after: null }),
    "Step 1 of 3: A comfortable level. To hear the data, press Ctrl+Shift+Space.",
  );
  assert.equal(
    say({ kind: "step", step: "yourData", after: "startStop" }),
    "All sound is stopped. Step 3 of 3: Your own data. To open a file of your own, press Ctrl+O.",
  );
  const without = words({
    "transport.playPause": "",
    "file.open": "",
    "transport.stopAll": "",
  });
  for (const step of STEPS) {
    assert.match(
      without({ kind: "step", step, after: null }),
      /in the command palette/,
    );
    const registry = new CommandRegistry(DEFAULT_KEYMAP, "mac");
    for (const text of stepText(t, registry, step)) assert.match(text, /\.$/);
  }
  assert.match(say({ kind: "ended" }), /Your project is under Open recent\.$/);
});

test("hs_06_louder_and_softer_move_two_decibels_within_the_range", () => {
  assert.deepEqual(stepVolume(-20, 1), { volumeDb: -18, end: null });
  assert.deepEqual(stepVolume(-20, -1), { volumeDb: -22, end: null });
  assert.deepEqual(stepVolume(-1, 1), { volumeDb: 0, end: "highest" });
  assert.deepEqual(stepVolume(0, 1), { volumeDb: 0, end: "highest" });
  assert.deepEqual(stepVolume(-59, -1), { volumeDb: -60, end: "lowest" });
});
