// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The tutorial's steps (B07-T01; ADR-0017 "The tutorial"): done by what happened, stored
// without how the person did, and quiet about data of their own.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import { createLocalizer } from "@sonarithm/i18n";
import type { TutorialData, TutorialSettings } from "@sonarithm/ipc";

import { DEFAULT_KEYMAP } from "../src/commands/keymap.ts";
import { CommandRegistry } from "../src/commands/registry.ts";
import { stepVolume } from "../src/transport/volume.ts";
import type { TutorialSpeech } from "../src/tutorial/flow.ts";
import { stepFrom, STEPS, TutorialFlow } from "../src/tutorial/flow.ts";
import type { Practice } from "../src/tutorial/practice.ts";
import { monthOf, readDegrees, truth } from "../src/tutorial/practice.ts";
import {
  soundInWords,
  speechText,
  stepText,
  YEAR_WARMEST,
} from "../src/tutorial/texts.ts";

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

/** One rise and one fall, warmest in month 10. */
const LATE = [1, 3, 4, 7, 9, 12, 15, 18, 21, 24, 13, 2];

function setup(opens = true, at: TutorialSettings["step"] = null) {
  const opened: TutorialData[] = [];
  const said: TutorialSpeech[] = [];
  const saved: TutorialSettings[] = [];
  const flow = new TutorialFlow({
    open: (data) => {
      opened.push(data);
      return Promise.resolve(opens ? LATE : null);
    },
    seed: () => 4294967295,
    save: (tutorial) => saved.push(tutorial),
    say: (speech) => said.push(speech),
  });
  flow.load({ state: at === null ? "new" : "ended", step: at });
  const kinds = () =>
    said.map((speech) =>
      speech.kind === "step" ? `step ${speech.step}` : speech.kind,
    );
  return { flow, opened, said, saved, kinds };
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

/** Lets the data of the next step open. */
const settled = () => new Promise((resolve) => setImmediate(resolve));

test("b07_t01_start_and_stop_needs_both_and_no_race_with_the_end", async () => {
  const { flow, kinds } = setup();
  await flow.start();
  flow.done();
  // Stop all audio before anything was played is no answer.
  flow.silenced();
  await settled();
  assert.equal(flow.snapshot().step, "startStop");
  // Data that ends by itself was not stopped; Stop all audio still counts after it.
  flow.transport(true);
  flow.finished();
  flow.transport(false);
  flow.stopped();
  await settled();
  assert.equal(flow.snapshot().step, "startStop");
  // A stop is heard of twice, and ends the step once.
  flow.silenced();
  flow.stopped();
  await settled();
  assert.equal(flow.snapshot().step, "highIsMore");
  flow.silenced();
  flow.stopped();
  await settled();
  assert.equal(flow.snapshot().step, "highIsMore");
  flow.back();
  await settled();
  flow.transport(true);
  flow.transport(false);
  flow.stopped();
  await settled();
  assert.deepEqual(kinds().slice(-3), [
    "step highIsMore",
    "step startStop",
    "step highIsMore",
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
  for (let i = 0; i < STEPS.length - 1; i += 1) {
    flow.skip();
    await settled();
  }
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
  assert.equal(stepFrom("move"), "yourData");
});

test("b07_t01_every_step_has_its_words_and_the_persons_own_keys", () => {
  const words = (keymap: Record<string, string>) => {
    const registry = new CommandRegistry(DEFAULT_KEYMAP, "windows");
    registry.configure(keymap, true);
    return (speech: TutorialSpeech) => speechText(t, registry, speech, true);
  };
  const say = words({});
  assert.equal(
    say({ kind: "step", step: "level", after: null, practice: null }),
    "Step 1 of 5: A comfortable level. To hear the data, press Ctrl+Shift+Space.",
  );
  assert.equal(
    say({ kind: "step", step: "yourData", after: "startStop", practice: null }),
    "All sound is stopped. Step 5 of 5: Your own data. To open a file of your own, press Ctrl+O.",
  );
  const without = words({
    "transport.playPause": "",
    "file.open": "",
    "transport.stopAll": "",
  });
  for (const step of STEPS) {
    assert.match(
      without({ kind: "step", step, after: null, practice: ROUND }),
      /in the command palette/,
    );
    const registry = new CommandRegistry(DEFAULT_KEYMAP, "mac");
    for (const text of stepText(t, registry, step)) assert.match(text, /\.$/);
  }
  assert.match(say({ kind: "ended" }), /Your project is under Open recent\.$/);
});

/** A round of LATE that asks about month 3. */
const ROUND: Practice = {
  seed:
    Array.from({ length: 100 }, (_, i) => i).find((i) => monthOf(i) === 3) ?? 0,
  round: 1,
  values: LATE,
  said: null,
  again: false,
};

test("b07_t01_degrees_are_read_as_people_type_them", () => {
  const words = t.format("tutorial-read-value-words");
  const read = (text: string) => readDegrees(text, words);
  for (const [text, value] of [
    ["21", 21],
    [" 21 ", 21],
    ["21.5", 21.5],
    ["21,5", 21.5],
    [",5", 0.5],
    ["21.", 21],
    ["21 degrees", 21],
    ["1 degree", 1],
    ["About 21 Degrees Celsius.", 21],
    ["21\u00b0", 21],
    ["21 \u00b0C", 21],
    ["21\u2103", 21],
    ["21c", 21],
    ["-3", -3],
    ["\u22123", -3],
    ["- 3", -3],
    ["+3", 3],
    ["-0", 0],
    ["\uff12\uff11", 21],
    ["12.3456", 12.35],
  ] as const) {
    assert.ok(Object.is(read(text), value), `${text}: ${String(read(text))}`);
  }
  // Never guessed: two numbers, another unit, a word, a slip of the keys, or nothing.
  for (const text of [
    "",
    "  ",
    "degrees",
    "twenty",
    "21 or 22",
    "20-22",
    "2 1",
    "1.000.000",
    "70 Fahrenheit",
    "70 \u00b0F",
    "minus 3",
    "1e5",
    "1234567",
    "x21",
  ]) {
    assert.equal(read(text), null, text);
  }
});

test("b07_t01_a_seed_names_its_month_and_every_month_is_asked_about", () => {
  const months = Array.from({ length: 240 }, (_, seed) => monthOf(seed));
  for (let month = 1; month <= 12; month += 1) {
    const times = months.filter((asked) => asked === month).length;
    assert.ok(times >= 8, `month ${String(month)}: ${String(times)} times`);
  }
  assert.equal(new Set(months).size, 12);
  assert.equal(monthOf(4294967295), monthOf(4294967295));
  // A change of the rule would ask other questions than the ones a test has recorded.
  assert.deepEqual(months.slice(0, 5), [11, 4, 8, 8, 1]);
});

test("b07_t01_practice_asks_hears_and_says_what_it_was", async () => {
  const { flow, opened, said, saved, kinds } = setup(true, "readValue");
  await flow.resume();
  assert.deepEqual(opened, [{ practice: { seed: 4294967295 } }]);
  // Something that is no number is asked again, and is no answer.
  flow.answer(null);
  assert.equal(flow.snapshot().practice?.again, true);
  await flow.another();
  assert.equal(opened.length, 1);
  flow.answer(18);
  // One answer for each round.
  flow.answer(19);
  assert.equal(flow.snapshot().practice?.said, 18);
  assert.equal(flow.snapshot().practice?.again, false);
  flow.repeat();
  await flow.another();
  // The seed after the largest is 0.
  assert.deepEqual(opened.at(-1), { practice: { seed: 0 } });
  assert.equal(flow.snapshot().practice?.round, 2);
  assert.equal(flow.snapshot().practice?.said, null);
  assert.deepEqual(kinds(), [
    "step readValue",
    "askAgain",
    "feedback",
    "feedback",
    "round",
  ]);
  // What was answered is stored nowhere.
  assert.deepEqual(saved, [{ state: "running", step: "readValue" }]);
  flow.skip();
  assert.equal(flow.snapshot().step, "yourData");
  assert.equal(flow.snapshot().practice, null);
  // The last step needs no data of its own.
  assert.equal(opened.length, 2);
  assert.equal(said.length, 6);
});

test("b07_t01_where_the_answer_goes_is_said_once_in_a_step", async () => {
  const { flow, kinds } = setup(true, "highIsMore");
  await flow.resume();
  for (let i = 0; i < 2; i += 1) {
    flow.transport(true);
    flow.transport(false);
  }
  assert.deepEqual(kinds(), ["step highIsMore", "answerHint"]);
});

test("b07_t01_practice_waits_when_its_data_has_gone", async () => {
  const { flow, opened, kinds } = setup(true, "readValue");
  await flow.resume();
  flow.data(false, false);
  assert.equal(flow.snapshot().practice, null);
  flow.answer(18);
  assert.deepEqual(kinds(), ["step readValue", "waiting"]);
  // Another step does not take the person's data away; Continue does, and asks first.
  flow.back();
  assert.equal(flow.snapshot().step, "highIsMore");
  assert.equal(opened.length, 1);
  await flow.resume();
  assert.equal(opened.length, 2);
  assert.notEqual(flow.snapshot().practice, null);
});

test("b07_t01_data_that_does_not_open_leaves_the_step", async () => {
  const saved: TutorialSettings[] = [];
  let opens = true;
  const flow = new TutorialFlow({
    open: () => Promise.resolve(opens ? LATE : null),
    seed: () => 1,
    save: (tutorial) => saved.push(tutorial),
    say: () => undefined,
  });
  await flow.start();
  flow.done();
  opens = false;
  flow.skip();
  await settled();
  assert.equal(flow.snapshot().step, "startStop");
  opens = true;
  // "End for now" while the data opens: nothing begins behind the person's back.
  flow.skip();
  flow.end();
  await settled();
  assert.equal(flow.snapshot().step, null);
  assert.deepEqual(saved.at(-1), { state: "ended", step: "startStop" });
});

test("b07_t01_the_feedback_is_two_facts", () => {
  const registry = new CommandRegistry(DEFAULT_KEYMAP, "windows");
  const say = (
    step: "highIsMore" | "readValue",
    said: Practice["said"],
    values: readonly number[] = LATE,
  ) =>
    speechText(
      t,
      registry,
      { kind: "feedback", step, practice: { ...ROUND, values, said } },
      false,
    );
  assert.equal(say("readValue", 18), "It was 4 degrees. You said 18.");
  assert.equal(say("readValue", 4.5), "It was 4 degrees. You said 4.5.");
  assert.equal(say("readValue", 4), "It was 4 degrees, as you said.");
  const cold = [0, 0.5, 1, 9, 8, 7, 6, 5, 4, 3, 2, 1];
  assert.equal(say("readValue", 1, cold), "It was 1 degree, as you said.");
  assert.equal(
    say("highIsMore", "middle"),
    "It was warmest at the end. You said in the middle.",
  );
  assert.equal(
    say("highIsMore", "end"),
    "It was warmest at the end, as you said.",
  );
  assert.equal(truth("highIsMore", { ...ROUND, values: cold }), "start");
});

test("b07_t01_the_question_comes_before_the_sound_and_the_key", () => {
  const registry = new CommandRegistry(DEFAULT_KEYMAP, "windows");
  const say = (speech: TutorialSpeech) =>
    speechText(t, registry, speech, false);
  assert.equal(
    say({
      kind: "step",
      step: "readValue",
      after: null,
      practice: ROUND,
    }),
    "Step 4 of 5: Read a value. About how many degrees is it in month 3? To hear the data, press Ctrl+Shift+Space.",
  );
  assert.equal(
    say({ kind: "round", step: "readValue", practice: ROUND }),
    "Other data. About how many degrees is it in month 3? To hear the data, press Ctrl+Shift+Space.",
  );
  assert.equal(
    say({ kind: "askAgain", step: "readValue", practice: ROUND }),
    "About how many degrees is it in month 3? Type one number, such as 12 or 12.5.",
  );
  assert.match(
    say({ kind: "step", step: "readValue", after: null, practice: null }),
    /The tutorial is waiting\./,
  );
});

test("b07_t01_the_sound_is_there_in_words", () => {
  const year = JSON.parse(
    readFileSync(
      new URL(
        "../../../crates/sonarithm-app/tutorial/year.json",
        import.meta.url,
      ),
      "utf8",
    ),
  ) as { month: number; temperature: number }[];
  const [top] = [...year].sort((a, b) => b.temperature - a.temperature);
  assert.equal(top?.month, YEAR_WARMEST);
  assert.equal(
    soundInWords(t, "level", null),
    "The sound rises until month 7, and then it falls.",
  );
  assert.equal(
    soundInWords(t, "readValue", ROUND),
    "The sound rises until month 10, and then it falls.",
  );
});

test("hs_06_louder_and_softer_move_two_decibels_within_the_range", () => {
  assert.deepEqual(stepVolume(-20, 1), { volumeDb: -18, end: null });
  assert.deepEqual(stepVolume(-20, -1), { volumeDb: -22, end: null });
  assert.deepEqual(stepVolume(-1, 1), { volumeDb: 0, end: "highest" });
  assert.deepEqual(stepVolume(0, 1), { volumeDb: 0, end: "highest" });
  assert.deepEqual(stepVolume(-59, -1), { volumeDb: -60, end: "lowest" });
});
