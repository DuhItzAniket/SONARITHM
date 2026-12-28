// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The UI's side of the explorer's toggles (B03-T09, keyboard §5.5): a muted announcement
// is logged, not spoken, and the plot's highlight follows the effective visual modality.
import assert from "node:assert/strict";
import { test } from "node:test";

import type { AnnouncementInfo } from "@sonarithm/ipc";

import type {
  Announcement,
  RoutedAnnouncer,
} from "../src/announcer/announcer.ts";
import { deliver, logged } from "../src/announcer/feed.ts";
import { speechOn, visualOn } from "../src/explorer/effective.ts";

function recorder(): { said: string[]; announcer: RoutedAnnouncer } {
  const said: string[] = [];
  const announcer: RoutedAnnouncer = {
    announce({ text }) {
      said.push(text);
    },
    setRoute() {
      // One route is enough here.
    },
    route: "liveRegion",
  };
  return { said, announcer };
}

const info = (muted: boolean): AnnouncementInfo => ({
  seq: 1,
  speech: "Row 3",
  display: "Row 3",
  class: "navigation",
  assertive: false,
  interrupt: false,
  selfVoiced: false,
  node: null,
  muted,
  ticket: null,
});

test("b03_t09_a_muted_announcement_is_logged_not_spoken", () => {
  const { said, announcer } = recorder();
  assert.equal(deliver(info(true), announcer).display, "Row 3");
  assert.deepEqual(said, []);
  deliver(info(false), announcer);
  assert.deepEqual(said, ["Row 3"]);
});

test("b03_t09_the_highlight_follows_the_effective_visual_modality", () => {
  const visual = (value: unknown) => ({
    key: "interaction.modalities.visual",
    value,
    layer: "session" as const,
  });
  assert.equal(visualOn([visual(false)]), false);
  assert.equal(visualOn([visual(true)]), true);
  // Not reported: the default, on (A11Y-10).
  assert.equal(visualOn([]), true);
});

/** The UI's announcer over `announcer`, with the history it writes. */
function ui() {
  const { said, announcer } = recorder();
  const history: string[] = [];
  const speaker = logged(announcer, ({ display }) => {
    history.push(display);
  });
  const say = (text: string, rest: Partial<Announcement> = {}) => {
    speaker.announce({ text, assertive: false, ...rest });
  };
  return { said, history, speaker, say };
}

test("b03_t09_with_speech_off_the_uis_own_texts_are_logged_not_spoken", () => {
  const { said, history, speaker, say } = ui();
  speaker.setSpeech(true);
  say("Spec applied.");
  speaker.setSpeech(false);
  say("Project saved.");
  say("3 commands", { live: "palette" });
  // Errors and alarms are never muted (INFER, OD-30), polite ones included.
  say("Cannot format the spec.", { error: true });
  say("Export failed.", { assertive: true });
  speaker.setSpeech(true);
  say("Spec applied again.");
  assert.deepEqual(said, [
    "Spec applied.",
    "Cannot format the spec.",
    "Export failed.",
    "Spec applied again.",
  ]);
  assert.deepEqual(history, [
    "Spec applied.",
    "Project saved.",
    "3 commands",
    "Cannot format the spec.",
    "Export failed.",
    "Spec applied again.",
  ]);
});

test("b03_t09_a_text_waits_until_the_app_core_says_whether_speech_is_on", () => {
  for (const [on, heard] of [
    [true, ["Failed.", "Restart needed.", "Opened."]],
    [false, ["Failed."]],
    // A host that cannot say leaves nobody in silence.
    [null, ["Failed.", "Restart needed.", "Opened."]],
  ] as const) {
    const { said, history, speaker, say } = ui();
    say("Restart needed.");
    say("Failed.", { assertive: true });
    say("Opened.");
    assert.deepEqual(said, ["Failed."]);
    speaker.setSpeech(on);
    assert.deepEqual(said, heard);
    assert.deepEqual(history, ["Restart needed.", "Failed.", "Opened."]);
    // A later failure to ask keeps what was known.
    speaker.setSpeech(null);
    say("Saved.");
    assert.equal(said.includes("Saved."), on !== false);
  }
});

test("b03_t09_speech_is_on_unless_the_app_core_says_off", () => {
  const speech = (value: boolean) => [
    {
      key: "interaction.modalities.speech",
      value,
      layer: "session" as const,
    },
  ];
  assert.equal(speechOn(speech(true)), true);
  assert.equal(speechOn(speech(false)), false);
  assert.equal(speechOn([]), true);
});
