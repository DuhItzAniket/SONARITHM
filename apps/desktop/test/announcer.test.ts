// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The announcer and its two routes (B03-T04; 08 §4, OD-05).
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { createLocalizer } from "@sonarithm/i18n";

import type {
  Announcement,
  LiveRegionSink,
  NativeAnnouncer,
  Politeness,
  Schedule,
} from "../src/announcer/announcer.ts";
import {
  createLiveRegionAnnouncer,
  createRoutedAnnouncer,
} from "../src/announcer/announcer.ts";
import { deliver } from "../src/announcer/feed.ts";
import { joinAnnouncements } from "../src/announcer/join.ts";

const dir = new URL(
  "../../../crates/sonarithm-i18n/locales/en-US/",
  import.meta.url,
);
const join = joinAnnouncements(
  createLocalizer(
    "en-US",
    readdirSync(dir)
      .filter((name) => name.endsWith(".ftl"))
      .sort()
      .map((name) => readFileSync(new URL(name, dir), "utf8")),
  ),
);
/** Runs at once: for tests of the route, not of the wait. */
const atOnce: Schedule = (run) => {
  run();
  return () => undefined;
};

/** A sink that records writes, and a schedule run by hand. */
function harness() {
  const writes: [Politeness, string][] = [];
  const sink: LiveRegionSink = {
    set(politeness, text) {
      writes.push([politeness, text]);
    },
  };
  const queue = new Set<() => void>();
  const schedule: Schedule = (run) => {
    queue.add(run);
    return () => queue.delete(run);
  };
  const flush = () => {
    for (const run of [...queue]) {
      queue.delete(run);
      run();
    }
  };
  return { writes, sink, schedule, flush };
}

test("a11y_17_live_region_clears_then_sets", () => {
  const h = harness();
  const live = createLiveRegionAnnouncer(h.sink, join, h.schedule);
  live.announce({ text: "28.7 °C", assertive: false });
  assert.deepEqual(h.writes, [["polite", ""]]);
  h.flush();
  assert.deepEqual(h.writes, [
    ["polite", ""],
    ["polite", "28.7 °C"],
  ]);
});

/** The texts a region was given, without the clears. */
const heard = (h: ReturnType<typeof harness>) =>
  h.writes.filter(([, text]) => text !== "").map(([, text]) => text);

const message = (text: string) => ({ text, assertive: false });
const move = (text: string) => ({ text, assertive: false, passing: true });

test("a11y_17_message_then_message_both_are_spoken_in_order", () => {
  const h = harness();
  const live = createLiveRegionAnnouncer(h.sink, join, h.schedule);
  live.announce(message("Track t plays the mallet until then."));
  live.announce(message("Spec applied, with 1 warning."));
  h.flush();
  assert.deepEqual(heard(h), [
    "Track t plays the mallet until then. Spec applied, with 1 warning.",
  ]);
});

test("a11y_17_message_then_cursor_move_both_are_spoken_the_move_first", () => {
  const h = harness();
  const live = createLiveRegionAnnouncer(h.sink, join, h.schedule);
  live.announce(message("Export finished."));
  for (const text of ["1 °C", "2 °C", "3 °C"]) live.announce(move(text));
  h.flush();
  // Navigation is the higher priority (keyboard §9.1), and only the latest is left.
  assert.deepEqual(heard(h), ["3 °C. Export finished."]);
});

test("a11y_17_cursor_move_then_message_both_are_spoken", () => {
  const h = harness();
  const live = createLiveRegionAnnouncer(h.sink, join, h.schedule);
  live.announce(move("2 °C"));
  live.announce(message("Export finished."));
  h.flush();
  assert.deepEqual(heard(h), ["2 °C. Export finished."]);
});

test("a11y_17_only_the_latest_of_fast_cursor_moves_is_spoken", () => {
  const h = harness();
  const live = createLiveRegionAnnouncer(h.sink, join, h.schedule);
  for (let i = 1; i <= 100; i++) live.announce(move(`Point ${String(i)}`));
  h.flush();
  h.flush();
  assert.deepEqual(heard(h), ["Point 100"]);
  // A text with a live kind is passing too.
  live.announce({ text: "3 commands", assertive: false, live: "count" });
  live.announce({ text: "2 commands", assertive: false, live: "count" });
  h.flush();
  assert.deepEqual(heard(h), ["Point 100", "2 commands"]);
});

test("a11y_17_repeated_identical_text_is_spoken_once_while_it_waits_and_again_later", () => {
  const h = harness();
  const live = createLiveRegionAnnouncer(h.sink, join, h.schedule);
  live.announce(message("Nothing to undo."));
  live.announce(message("Nothing to undo."));
  h.flush();
  assert.deepEqual(heard(h), ["Nothing to undo."]);
  h.flush();
  live.announce(message("Nothing to undo."));
  h.flush();
  assert.deepEqual(heard(h), ["Nothing to undo.", "Nothing to undo."]);
  h.flush();
  // One that the next says again at its start is not said twice.
  live.announce(message("Anchor added."));
  live.announce(message("Anchor added. The fit is good."));
  h.flush();
  assert.equal(heard(h).at(-1), "Anchor added. The fit is good.");
});

test("a11y_17_a_message_just_set_is_not_cleared_at_once_for_the_next_text", () => {
  const h = harness();
  const live = createLiveRegionAnnouncer(h.sink, join, h.schedule);
  live.announce(message("Saved."));
  h.flush();
  live.announce(move("1 °C"));
  live.announce(move("2 °C"));
  assert.deepEqual(h.writes.at(-1), ["polite", "Saved."]);
  h.flush();
  assert.deepEqual(h.writes.at(-1), ["polite", ""]);
  h.flush();
  assert.deepEqual(heard(h), ["Saved.", "2 °C"]);
  // A move just set gives way at once.
  live.announce(move("3 °C"));
  assert.deepEqual(h.writes.at(-1), ["polite", ""]);
});

test("a11y_17_errors_are_never_replaced", () => {
  const h = harness();
  const live = createLiveRegionAnnouncer(h.sink, join, h.schedule);
  live.announce({ text: "Device lost.", assertive: true, passing: true });
  live.announce({ text: "Clipped.", assertive: true, passing: true });
  h.flush();
  assert.deepEqual(heard(h), ["Device lost. Clipped."]);
});

test("a11y_17_the_app_cores_interrupt_decides_what_is_passing", () => {
  const { announcements, live } = spyLive();
  const announcer = createRoutedAnnouncer({ live, native: null, join });
  const info = {
    seq: 1,
    speech: "28.7 degrees",
    display: "28.7 °C",
    class: "navigation" as const,
    assertive: false,
    interrupt: true,
    selfVoiced: false,
    node: null,
    muted: false,
    ticket: null,
  };
  deliver(info, announcer);
  deliver({ ...info, class: "status", interrupt: false }, announcer);
  assert.deepEqual(
    announcements.map((a) => a.passing),
    [true, false],
  );
});

test("a11y_17_the_native_route_collects_as_live_regions_do", async () => {
  const h = harness();
  const sent: [string, boolean][] = [];
  const { announcements, live } = spyLive();
  let works = true;
  const announcer = createRoutedAnnouncer({
    live,
    native: {
      announce(text, _assertive, passing) {
        if (!works) return Promise.reject(new Error("no UI Automation here"));
        sent.push([text, passing]);
        return Promise.resolve();
      },
    },
    join,
    schedule: h.schedule,
    route: "native",
  });
  announcer.announce(message("Track t plays the mallet until then."));
  announcer.announce(message("Spec applied."));
  announcer.announce(move("1 °C"));
  announcer.announce(move("2 °C"));
  h.flush();
  // One that holds a message is a message: the host must not let it be replaced.
  assert.deepEqual(sent, [
    ["2 °C. Track t plays the mallet until then. Spec applied.", false],
  ]);
  h.flush();
  announcer.announce(move("4 °C"));
  h.flush();
  assert.deepEqual(sent.at(-1), ["4 °C", true]);
  // Joined texts that fall back stay a message.
  works = false;
  announcer.announce(message("Saved."));
  announcer.announce(move("3 °C"));
  h.flush();
  await Promise.resolve();
  await Promise.resolve();
  assert.deepEqual(announcements, [
    { text: "3 °C. Saved.", assertive: false, passing: false },
  ]);
});

test("assertive and polite use separate regions and do not supersede each other", () => {
  const h = harness();
  const live = createLiveRegionAnnouncer(h.sink, join, h.schedule);
  live.announce({ text: "Device lost.", assertive: true });
  live.announce({ text: "Paused.", assertive: false });
  h.flush();
  assert.deepEqual(
    h.writes.filter(([, text]) => text !== ""),
    [
      ["assertive", "Device lost."],
      ["polite", "Paused."],
    ],
  );
});

function spyLive() {
  const said: string[] = [];
  const announcements: Announcement[] = [];
  return {
    said,
    announcements,
    live: {
      announce: (a: Announcement) => {
        said.push(a.text);
        announcements.push(a);
      },
    },
  };
}

test("od_05_live_regions_are_the_default_route", () => {
  const { said, live } = spyLive();
  const native: NativeAnnouncer = {
    announce: () => Promise.reject(new Error("must not be called")),
  };
  const announcer = createRoutedAnnouncer({ live, native, join });
  assert.equal(announcer.route, "liveRegion");
  announcer.announce({ text: "hello", assertive: false });
  assert.deepEqual(said, ["hello"]);
});

test("od_05_the_native_route_is_used_when_selected", async () => {
  const { said, live } = spyLive();
  const sent: [string, boolean, boolean][] = [];
  const native: NativeAnnouncer = {
    announce(text, assertive, passing) {
      sent.push([text, assertive, passing]);
      return Promise.resolve();
    },
  };
  const announcer = createRoutedAnnouncer({
    live,
    native,
    join,
    schedule: atOnce,
    route: "native",
  });
  announcer.announce({ text: "Clipped.", assertive: true });
  await Promise.resolve();
  assert.deepEqual(sent, [["Clipped.", true, false]]);
  assert.deepEqual(said, []);
});

test("od_05_the_native_route_falls_back_to_live_regions", async () => {
  const { said, live } = spyLive();
  let fellBack = false;
  const failing: NativeAnnouncer = {
    announce: () => Promise.reject(new Error("no UI Automation here")),
  };
  const announcer = createRoutedAnnouncer({
    live,
    native: failing,
    join,
    schedule: atOnce,
    route: "native",
    onFallback: () => {
      fellBack = true;
    },
  });
  announcer.announce({ text: "one", assertive: false });
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(said, ["one"]);
  assert.equal(fellBack, true);

  // A host without a native route (Linux, the mock) uses live regions.
  const none = createRoutedAnnouncer({
    live,
    native: null,
    join,
    route: "native",
  });
  none.announce({ text: "two", assertive: false });
  assert.deepEqual(said, ["one", "two"]);
});

test("b01_t04 meters are never announced", () => {
  // Meter frames arrive up to 30 times a second (09 §2). Speaking them would bury every
  // other announcement, so no code that reads meters may reach the announcer, and the
  // announcement feed listens to the `announcements` channel only.
  const src = new URL("../src/", import.meta.url);
  const files = readdirSync(src, { recursive: true, encoding: "utf8" }).filter(
    (file) => /\.tsx?$/.test(file),
  );
  const readsMeters = /\.meters\(|"meters"/;
  const offenders = files.filter((file) => {
    const source = readFileSync(new URL(file, src), "utf8");
    return readsMeters.test(source) && /announce/i.test(source);
  });
  assert.deepEqual(offenders, []);
  const feed = readFileSync(new URL("announcer/feed.ts", src), "utf8");
  assert.deepEqual(
    [...feed.matchAll(/subscribe\(\s*"([a-z]+)"/g)].map((m) => m[1]),
    ["announcements"],
  );
});
