// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The announcement history (A11Y-24; keyboard §9.1; #502): what the UI says itself is
// logged too, and an announcement that updates on every keystroke keeps one entry.
import assert from "node:assert/strict";
import { test } from "node:test";

import type { RoutedAnnouncer } from "../src/announcer/announcer.ts";
import { logged } from "../src/announcer/feed.ts";
import type { HistoryEntry } from "../src/announcer/history.ts";
import { LOG_LIMIT, append } from "../src/announcer/history.ts";

function speaker(): { said: string[]; announcer: RoutedAnnouncer } {
  const said: string[] = [];
  let route: RoutedAnnouncer["route"] = "liveRegion";
  const announcer: RoutedAnnouncer = {
    announce({ text }) {
      said.push(text);
    },
    setRoute(next) {
      route = next;
    },
    get route() {
      return route;
    },
  };
  return { said, announcer };
}

const entry = (id: string, live?: string): HistoryEntry => ({
  id,
  display: id,
  ...(live === undefined ? {} : { live }),
});

test("a11y_24_ui_announcements_are_spoken_and_logged", () => {
  const { said, announcer } = speaker();
  let history: readonly HistoryEntry[] = [];
  const ui = logged(announcer, (e) => {
    history = append(history, e);
  });
  ui.setSpeech(true);
  ui.announce({ text: "Sorted by Temperature, ascending", assertive: false });
  ui.announce({
    text: "The GPU setting applies after a restart",
    assertive: false,
  });
  assert.deepEqual(said, [
    "Sorted by Temperature, ascending",
    "The GPU setting applies after a restart",
  ]);
  assert.deepEqual(
    history.map((e) => e.display),
    [
      "Sorted by Temperature, ascending",
      "The GPU setting applies after a restart",
    ],
  );
  // Unique ids, and the route is the wrapped announcer's.
  assert.notEqual(history[0]?.id, history[1]?.id);
  ui.setRoute("native");
  assert.equal(announcer.route, "native");
  assert.equal(ui.route, "native");
});

test("keyboard_9_1_typing_five_characters_in_the_palette_leaves_one_count_entry", () => {
  const { said, announcer } = speaker();
  let history: readonly HistoryEntry[] = [];
  const ui = logged(announcer, (e) => {
    history = append(history, e);
  });
  ui.setSpeech(true);
  // The palette opens, then each of five characters narrows the results.
  for (const count of [120, 40, 12, 5, 2, 1]) {
    ui.announce({
      text: `${String(count)} commands`,
      assertive: false,
      live: "palette-count",
    });
  }
  // Every count is heard; the history keeps the last one heard.
  assert.equal(said.length, 6);
  assert.deepEqual(
    history.map((e) => e.display),
    ["1 commands"],
  );
});

test("keyboard_9_1_only_consecutive_entries_of_one_live_kind_coalesce", () => {
  let history: readonly HistoryEntry[] = [];
  for (const e of [
    entry("rows 1-50", "table-window"),
    entry("rows 51-100", "table-window"),
    entry("Sorted ascending"),
    entry("rows 1-50 again", "table-window"),
    entry("x 0 to 5", "plot-range"),
    entry("x 0 to 2", "plot-range"),
    entry("Speech on"),
    entry("Speech on"),
  ]) {
    history = append(history, e);
  }
  assert.deepEqual(
    history.map((e) => e.display),
    [
      "rows 51-100",
      "Sorted ascending",
      "rows 1-50 again",
      "x 0 to 2",
      // Entries with no live kind are each kept, even when they repeat.
      "Speech on",
      "Speech on",
    ],
  );
});

test("the_history_keeps_the_latest_entries_up_to_its_limit", () => {
  let history: readonly HistoryEntry[] = [];
  for (let i = 0; i < LOG_LIMIT + 5; i += 1) {
    history = append(history, entry(String(i)));
  }
  assert.equal(history.length, LOG_LIMIT);
  assert.equal(history[0]?.id, "5");
  assert.equal(history.at(-1)?.id, String(LOG_LIMIT + 4));
});
