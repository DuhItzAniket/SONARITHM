// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// F-239: what the level meter reads from the meter frames, with the time given, so that
// nothing here waits. The frames come 30 times a second while it plays.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";
import type { MeterFrame } from "@sonarithm/ipc";

import {
  answerText,
  readingText,
  valueText,
} from "../src/transport/level-text.ts";
import type { LevelContext } from "../src/transport/level.ts";
import { LevelClock, followLevel } from "../src/transport/level.ts";

const LOCALES = new URL(
  "../../../crates/sonarithm-i18n/locales/en-US/",
  import.meta.url,
);
const t = createLocalizer(
  SOURCE_LOCALE,
  readdirSync(LOCALES)
    .sort()
    .map((name) => readFileSync(new URL(name, LOCALES), "utf8")),
);

const PLAYING: LevelContext = {
  status: "playing",
  loaded: true,
  liveStream: null,
  liveWaiting: false,
  quiet: false,
  sonification: true,
  sound: "one",
};
const STOPPED: LevelContext = { ...PLAYING, status: "stopped" };
const PAUSED: LevelContext = { ...PLAYING, status: "paused" };

const gain = (db: number) => 10 ** (db / 20);

/** A clock with its own time, which plays frames as the app core sends them. */
class Player {
  readonly clock = new LevelClock();
  now = 100;
  position = 0;
  context = STOPPED;
  constructor() {
    this.clock.update(STOPPED, this.now);
  }
  set(next: LevelContext) {
    this.context = next;
    this.clock.update(next, this.now);
  }
  frame(part: Partial<MeterFrame> = {}) {
    this.clock.frame(
      {
        seq: 0,
        positionS: this.position,
        peak: [0, 0],
        limiting: false,
        last: false,
        ...part,
      },
      this.now,
    );
  }
  /** `seconds` of frames with these peaks; `moves` is false when the device has stalled. */
  play(
    seconds: number,
    peak: readonly [number, number],
    { limiting = false, moves = true } = {},
  ) {
    for (let i = 0; i < Math.round(seconds * 30); i += 1) {
      this.now += 1 / 30;
      if (moves) this.position += 1 / 30;
      this.frame({ peak, limiting });
    }
  }
  /** `seconds` without frames, looked at as often as the app does. */
  wait(seconds: number) {
    for (let i = 0; i < Math.round(seconds * 4); i += 1) {
      this.now += 0.25;
      this.clock.tick(this.now);
    }
  }
  get shown() {
    const { reading, mark } = this.clock.shown();
    return valueText(t, reading, mark);
  }
  answer(device: string | null = "Speakers", volumeDb: number | null = 0) {
    return answerText(t, this.clock.ask(this.now), device, volumeDb);
  }
}

const both = (db: number) => [gain(db), gain(db)] as const;

test("f_239 the meter shows the highest peak of the last 2 seconds, in words", () => {
  const p = new Player();
  assert.equal(p.shown, "Not playing");
  p.set(PLAYING);
  assert.equal(p.shown, "Starting");
  p.play(3, both(-14));
  assert.equal(p.shown, "-14 decibels");
  assert.equal(
    readingText(t, p.clock.shown().reading, "symbol"),
    t.format("unit-decibel", { style: "symbol", value: { number: -14 } }),
  );
  assert.equal(
    p.answer(),
    "SONARITHM is sending sound to Speakers, peak -14 decibels.",
  );
  assert.equal(
    p.answer(null),
    "SONARITHM is sending sound, peak -14 decibels.",
  );
});

test("f_239 the first number waits for the start-up ramp", () => {
  const p = new Player();
  p.set(PLAYING);
  // 06 §10: from −20 dB to the level within 500 ms.
  for (let i = 0; i < 15; i += 1) p.play(1 / 30, both(-30 + (20 * i) / 15));
  assert.equal(p.shown, "Starting");
  p.play(0.2, both(-10));
  assert.equal(p.shown, "-10 decibels");
});

test("f_239 the number changes at most every 2 seconds, another reading at once", () => {
  const p = new Player();
  p.set(PLAYING);
  const changes: number[] = [];
  p.clock.subscribe(() => changes.push(p.now));
  for (let i = 0; i < 60; i += 1) p.play(0.25, both(-10 - i / 2));
  assert.ok(changes.length >= 5, String(changes.length));
  for (let i = 1; i < changes.length; i += 1) {
    assert.ok((changes[i] ?? 0) - (changes[i - 1] ?? 0) >= 1.99);
  }
  p.set(PAUSED);
  assert.equal(p.shown, "Not playing");
});

test("f_239 a louder note is shown by its peak, not by its attack", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(4, both(-30));
  p.play(1 / 30, both(-22));
  p.play(0.4, both(-10));
  assert.equal(p.shown, "-10 decibels");
});

test("f_239 the attack of a note after silence is put right at once", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(1, both(-10));
  p.play(3, [0, 0]);
  assert.equal(p.shown, "Silent");
  p.play(1 / 30, both(-36));
  p.play(0.3, both(-10));
  assert.equal(p.shown, "-10 decibels");
});

test("f_239 between two notes the answer is still the note's level", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(1, both(-14));
  p.play(1, [0, 0]);
  assert.match(p.answer(), /peak -14 decibels/);
  p.play(1.5, [0, 0]);
  assert.equal(p.shown, "Silent");
  assert.equal(p.answer(), "Playing, but silent for 2 seconds.");
});

test("f_239 a very low volume is not called silence, and is named", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, [1e-4, 1e-4]);
  assert.equal(p.shown, "Below -60 decibels");
  assert.equal(
    p.answer("Speakers", -45),
    "Playing, very quiet: below -60 decibels. The sonification volume is -45 decibels.",
  );
  assert.equal(
    p.answer("Speakers", -3),
    "Playing, very quiet: below -60 decibels.",
  );
  assert.equal(p.clock.barAt(p.now), 0);
});

test("f_239 the reading is the first that applies", () => {
  const p = new Player();
  const live = { ...PLAYING, liveStream: "s1" };
  p.set({ ...PLAYING, sonification: false });
  p.play(3, [1e-7, 1e-7]);
  assert.equal(p.shown, "Sonification is off");
  assert.equal(
    p.answer(),
    'Playing, but sonification is off. "Sonification on or off" in the command palette turns it on.',
  );
  p.set({ ...PLAYING, sonification: false, status: "paused" });
  assert.equal(p.shown, "Not playing");
  p.set({ ...live, loaded: false, liveWaiting: true });
  assert.equal(p.shown, "Waiting for data");
  assert.equal(p.answer(), "Listening live, waiting for data.");
  p.wait(5);
  assert.equal(p.shown, "Waiting for data");
  p.set({ ...live, liveWaiting: true });
  assert.equal(p.shown, "Starting");
  assert.equal(p.answer(), "The sound is starting.");
  p.set(live);
  p.play(3.1, [0, 0]);
  assert.equal(p.shown, "Silent");
  assert.equal(p.answer(), "Listening live, silent for 3 seconds.");
  p.set({ ...live, quiet: true });
  assert.equal(p.shown, "No new data");
  assert.equal(p.answer(), "Listening live, no new data.");
  p.play(1, both(-20));
  assert.equal(p.shown, "-20 decibels");
});

test("f_239 a last frame empties the bar and says nothing about the state", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, both(-6));
  assert.ok(p.clock.barAt(p.now) > 0.8);
  // Listening to a stream takes over: its anchor comes first, then the last frame.
  p.set({ ...PLAYING, liveStream: "s1", loaded: false, liveWaiting: true });
  p.frame({ last: true });
  assert.equal(p.shown, "Waiting for data");
  assert.equal(p.clock.barAt(p.now), 0);
});

test("f_239 a last frame before the anchor that says paused is not silence", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, both(-14));
  const seen: string[] = [];
  p.clock.subscribe(() => seen.push(p.shown));
  p.frame({ last: true });
  p.clock.tick(p.now);
  p.set(PAUSED);
  assert.deepEqual(seen, ["Not playing"]);
});

test("f_239 no frames, or frames of a device that stalled, are no level", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, both(-14));
  p.wait(0.75);
  assert.equal(p.shown, "-14 decibels");
  p.wait(0.5);
  assert.equal(p.shown, "No reading");
  assert.equal(
    p.answer(),
    "Playing, but the app gets no level from the output.",
  );
  p.play(0.1, both(-14));
  assert.equal(p.shown, "-14 decibels");
  // The frames go on with the last peak, but the playhead stands still.
  p.play(1.2, both(-14), { moves: false });
  assert.equal(p.shown, "No reading");
  assert.equal(p.clock.barAt(p.now), 0);
});

test("f_239 a live stream that stands still in silence is not a stalled device", () => {
  const p = new Player();
  p.set({ ...PLAYING, liveStream: "s1" });
  p.play(3, both(-14));
  p.play(4, [0, 0], { moves: false });
  assert.equal(p.shown, "Silent");
  p.play(1.5, both(-14), { moves: false });
  assert.equal(p.shown, "No reading");
});

test("f_239 a page that was held up does not say that the output is gone", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, both(-14));
  p.now += 5;
  p.clock.tick(p.now);
  assert.equal(p.shown, "-14 decibels");
  p.wait(1.25);
  assert.equal(p.shown, "No reading");
});

test("f_239 play after a long pause does not begin with no reading", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, both(-14));
  p.set(PAUSED);
  p.now += 60;
  p.set(PLAYING);
  assert.equal(p.shown, "Starting");
  p.wait(1);
  assert.equal(p.shown, "Starting");
});

test("hs_02 limiting is marked while it lasts and stays marked until another sound", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, both(-1.2), { limiting: true });
  assert.equal(p.shown, "-1 decibel, limiting");
  assert.match(
    p.answer(),
    /peak -1 decibel\. The output is being limited\. A lower sonification volume in Preferences avoids it\.$/,
  );
  p.play(3, both(-14));
  assert.equal(p.shown, "-14 decibels, limited earlier");
  assert.match(p.answer(), /The output was limited earlier\.$/);
  // Pause and play again: the same sound.
  p.set(PAUSED);
  assert.equal(p.shown, "Not playing, limited earlier");
  // Only about playback: a point cue may be sounding.
  assert.equal(p.answer(), "Not playing.");
  p.set(PLAYING);
  assert.equal(p.shown, "Starting, limited earlier");
  // Stop, a seek (which pauses), then play: it starts anew.
  p.set(STOPPED);
  assert.equal(p.shown, "Not playing, limited earlier");
  p.set(PAUSED);
  p.set(PLAYING);
  assert.equal(p.shown, "Starting");
});

test("hs_02 a lower volume clears the mark though the limiter lets go a little later", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, both(-1.2), { limiting: true });
  p.clock.volumeChanged(p.now);
  p.play(0.6, both(-3), { limiting: true });
  p.play(20, both(-7));
  assert.equal(p.shown, "-7 decibels");
  // A volume that is still too high is marked again.
  p.play(3, both(-1.2), { limiting: true });
  p.clock.volumeChanged(p.now);
  p.play(1.5, both(-1.2), { limiting: true });
  assert.match(p.shown, /limiting$/);
});

test("hs_02 a stalled device does not go on limiting", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, both(-1.2), { limiting: true });
  p.play(5, both(-1.2), { limiting: true, moves: false });
  assert.equal(p.shown, "No reading, limited earlier");
});

test("hs_02 another score, another stream or another volume clears the mark", () => {
  const limited = () => {
    const p = new Player();
    p.set(PLAYING);
    p.play(3, both(-1.2), { limiting: true });
    p.play(3, both(-14));
    assert.match(p.shown, /limited earlier$/);
    return p;
  };
  const score = limited();
  score.set({ ...PAUSED, sound: "two" });
  score.set({ ...PLAYING, sound: "two" });
  assert.equal(score.shown, "Starting");
  const stream = limited();
  stream.set({ ...PLAYING, liveStream: "s1" });
  assert.equal(stream.shown, "Starting");
  const volume = limited();
  volume.clock.volumeChanged(volume.now);
  assert.equal(volume.shown, "-14 decibels");
});

test("f_239 sound on one side only is said", () => {
  const p = new Player();
  p.set(PLAYING);
  p.play(3, [gain(-14), 0]);
  assert.match(p.answer(), /, left side only, peak -14 decibels\.$/);
  p.play(3, [0, gain(-20)]);
  assert.match(p.answer(), /, right side only, peak -20 decibels\.$/);
});

test("dl_p09 the bar falls 24 dB a second and no frame is asked for while it is empty", () => {
  const asked: (() => void)[] = [];
  const reduced = {
    matches: false,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  };
  const before = { ...globalThis };
  Object.assign(globalThis, {
    window: { matchMedia: () => reduced },
    requestAnimationFrame: (run: () => void) => asked.push(run),
    cancelAnimationFrame: () => (asked.length = 0),
  });
  try {
    const p = new Player();
    p.now = performance.now() / 1000;
    const drawn: number[] = [];
    const stop = followLevel(p.clock, (fraction) => drawn.push(fraction));
    assert.deepEqual([asked.length, drawn], [0, [0]]);
    p.set(PLAYING);
    p.now += 0.001;
    p.frame({ peak: both(-30) });
    assert.equal(asked.length, 0, "Starting has no level");
    p.play(1, both(-30));
    assert.equal(asked.length, 1);
    assert.ok(Math.abs(p.clock.barAt(p.now) - 0.5) < 1e-6);
    assert.ok(Math.abs(p.clock.barAt(p.now + 0.5) - 0.3) < 1e-6);
    p.set(PAUSED);
    assert.deepEqual([asked.length, drawn.at(-1)], [0, 0]);
    // With reduced motion the bar follows the number, without animation frames.
    reduced.matches = true;
    p.set(PLAYING);
    p.play(1, both(-30));
    assert.deepEqual([asked.length, drawn.at(-1)], [0, 0.5]);
    stop();
  } finally {
    Object.assign(globalThis, {
      window: Reflect.get(before, "window"),
      requestAnimationFrame: Reflect.get(before, "requestAnimationFrame"),
      cancelAnimationFrame: Reflect.get(before, "cancelAnimationFrame"),
    });
  }
});
