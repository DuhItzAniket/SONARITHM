// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The UI's texts through the app core's queue (ADR-0017 "Announcements from the UI").
import assert from "node:assert/strict";
import { test } from "node:test";

import type { AnnouncementInfo } from "@sonarithm/ipc";

import type {
  Announcement,
  RoutedAnnouncer,
} from "../src/announcer/announcer.ts";
import { deliver, logged } from "../src/announcer/feed.ts";
import { createTextQueue } from "../src/announcer/text-queue.ts";

/** An announcer that records what it says. */
function spy(): { said: string[]; announcer: RoutedAnnouncer } {
  const said: string[] = [];
  return {
    said,
    announcer: {
      route: "liveRegion",
      setRoute: () => undefined,
      announce: ({ text }) => {
        said.push(text);
      },
    },
  };
}

/** The UI's announcer over a queue, with speech on, and its history. */
function harness() {
  const { said, announcer } = spy();
  const texts = createTextQueue();
  const history: string[] = [];
  const ui = logged(
    announcer,
    ({ display }) => {
      history.push(display);
    },
    texts,
  );
  ui.setSpeech(true);
  return { said, announcer, texts, history, ui };
}

/** The event with which a text comes back. */
const back = (text: string, ticket: number | null): AnnouncementInfo => ({
  seq: 1,
  speech: text,
  display: text,
  class: "status",
  assertive: false,
  interrupt: false,
  selfVoiced: false,
  node: null,
  muted: false,
  ticket,
});

const step = (text: string): Announcement => ({
  text,
  assertive: false,
  afterSound: true,
});

/** Lets every promise that can run do so. */
const settled = () => new Promise((resolve) => setTimeout(resolve, 0));

test("a_text_for_after_the_sound_is_said_when_it_comes_back_and_only_then", async () => {
  const h = harness();
  const sent: [string, number][] = [];
  h.texts.connect((text, ticket) => {
    sent.push([text, ticket]);
    return Promise.resolve(true);
  });
  h.ui.announce(step("Next: press W."));
  await settled();
  assert.deepEqual(sent, [["Next: press W.", 1]]);
  assert.deepEqual(h.said, [], "it waits for the app core");
  assert.deepEqual(h.history, ["Next: press W."], "the history has it already");
  deliver(back("Next: press W.", 1), h.announcer, h.texts);
  assert.deepEqual(h.said, ["Next: press W."]);
  // Every other text of the UI is said at once, as before.
  h.ui.announce({ text: "Saved.", assertive: false });
  assert.deepEqual(h.said, ["Next: press W.", "Saved."]);
  assert.equal(sent.length, 1);
});

test("a_text_the_app_core_does_not_take_is_said_here_once", async () => {
  for (const send of [
    () => Promise.reject(new Error("unknown command")),
    () => Promise.resolve(false),
  ]) {
    const h = harness();
    h.texts.connect(send);
    h.ui.announce(step("Next: press W."));
    await settled();
    assert.deepEqual(h.said, ["Next: press W."]);
    // A late event for it is not said again, nor is another text's lost.
    deliver(back("Next: press W.", 1), h.announcer, h.texts);
    assert.deepEqual(h.said, ["Next: press W."]);
    deliver(back("Paused. 12.5", null), h.announcer, h.texts);
    assert.deepEqual(h.said, ["Next: press W.", "Paused. 12.5"]);
  }
});

test("a_text_before_the_events_arrive_is_said_here", () => {
  const h = harness();
  h.ui.announce(step("Next: press W."));
  assert.deepEqual(h.said, ["Next: press W."]);
});

test("texts_reach_the_app_core_one_after_the_other", async () => {
  const h = harness();
  const sent: string[] = [];
  const answers: ((queued: boolean) => void)[] = [];
  h.texts.connect((text) => {
    sent.push(text);
    return new Promise((resolve) => {
      answers.push(resolve);
    });
  });
  h.ui.announce(step("First."));
  h.ui.announce(step("Second."));
  await settled();
  assert.deepEqual(sent, ["First."], "the second waits for the first's reply");
  answers[0]?.(true);
  await settled();
  assert.deepEqual(sent, ["First.", "Second."]);
});

test("od_30_with_speech_off_a_text_said_here_is_only_in_the_history", async () => {
  const h = harness();
  h.ui.setSpeech(false);
  h.texts.connect(() => Promise.resolve(false));
  h.ui.announce(step("Next: press W."));
  await settled();
  assert.deepEqual(h.said, []);
  assert.deepEqual(h.history, ["Next: press W."]);
  // Taken by the app core, it comes back muted.
  deliver({ ...back("Next: press W.", 2), muted: true }, h.announcer, h.texts);
  assert.deepEqual(h.said, []);
});
