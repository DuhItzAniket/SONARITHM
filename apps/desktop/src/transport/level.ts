// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * What the level meter shows (B01-T04, F-239): the meter frames, up to 30 a second, turned
 * into a reading that changes rarely, a mark for the limiter, and a bar that moves with the
 * sound. It is outside React, as the playhead's clock is (09 §2), and takes the time from
 * its caller, in seconds on one monotonic clock, so the tests need not wait.
 *
 * The frames say what SONARITHM sends to the output device. What the system and the device
 * do with it afterwards, their volume first of all, is not in them.
 */
import type { MeterFrame, TransportState } from "@sonarithm/ipc";

/** The meter's scale, in dB below full scale. */
export const LEVEL_FLOOR_DB = -60;

/**
 * Below this, nothing is sent that could be heard: −100 dB. The app core's level for
 * sonification that is off is −120 dB; the lowest volume, −60 dB, still sends sound.
 */
const SILENT = 1e-5;

/**
 * The time a reading looks back, and the least time between two numbers (INFER): longer than
 * the gaps between the notes of an ordinary pace, and slow enough to be read in braille or
 * at a screen reader's cursor.
 */
const WINDOW_S = 2;

/**
 * How long another number waits before it shows, so that the attack of a louder note is not
 * taken for its peak (one meter window is 50 ms).
 */
const RISE_S = 0.2;

/**
 * How long the first number waits for the start-up ramp, which raises playback from −20 dB
 * within 500 ms (06 §10).
 */
const SETTLE_S = 0.6;

/** After this long without a frame, or with a playhead that stands still, nothing is known. */
const LOST_S = 1;

/**
 * How long the limiter may need to let go after the volume was lowered: its release, from
 * several dB down, and one meter window.
 */
const LET_GO_S = 1;

/** A longer time between two looks means that the page was held up, not the output. */
const HELD_UP_S = 0.75;

/** How fast the bar falls after a peak, in dB per second (INFER). */
const FALL_DB_PER_S = 24;

/** What the meter reads: the first of these that applies, in this order. */
export type Reading =
  /** Playback is stopped or paused. It says nothing about a point cue, which has no frames. */
  | { readonly kind: "stopped" }
  /** Sonification is off (S). */
  | { readonly kind: "off" }
  /** A live stream has sent nothing yet. */
  | { readonly kind: "waiting" }
  /** The sound is about to come. */
  | { readonly kind: "starting" }
  /** The output gives no level, as when the device has stopped taking sound. */
  | { readonly kind: "none" }
  /** A live stream sends no rows at the moment. */
  | { readonly kind: "no-data" }
  /** Nothing sounds, though it plays. */
  | { readonly kind: "silent" }
  /** Sound goes out, below the meter's scale. */
  | { readonly kind: "low" }
  /** The highest peak of the louder channel, in whole dB. */
  | { readonly kind: "level"; readonly db: number };

/** Whether the limiter holds the output down now, or did since this sound started. */
export type LimitMark = "none" | "now" | "earlier";

/** What the meter shows, in words and numbers. */
export interface ShownLevel {
  readonly reading: Reading;
  readonly mark: LimitMark;
}

/** The answer to "is sound going out?", from the time just before the question. */
export interface LevelAnswer extends ShownLevel {
  /** The only channel with sound, or `both`. */
  readonly side: "left" | "right" | "both";
  /** For how many whole seconds nothing has sounded. */
  readonly silentS: number;
  /** Whether a live stream is listened to. */
  readonly live: boolean;
}

/** What the meter needs to know besides the frames. */
export interface LevelContext {
  readonly status: TransportState["status"] | "unknown";
  readonly loaded: boolean;
  /** The ID of the stream listened to. */
  readonly liveStream: string | null;
  readonly liveWaiting: boolean;
  /** Whether that stream has sent no rows for a while. */
  readonly quiet: boolean;
  /**
   * Whether sonification is on, from the settings in effect. The transport's `muted` can be
   * 2 s old, because S sends no clock anchor.
   */
  readonly sonification: boolean;
  /** Names the sound: another name is another sound. */
  readonly sound: string;
}

const NOTHING: LevelContext = {
  status: "unknown",
  loaded: false,
  liveStream: null,
  liveWaiting: false,
  quiet: false,
  sonification: true,
  sound: "",
};

const toDb = (peak: number) =>
  peak > 0 ? Math.min(0, 20 * Math.log10(peak)) : Number.NEGATIVE_INFINITY;

const fractionOf = (db: number) =>
  Math.min(1, Math.max(0, 1 - db / LEVEL_FLOOR_DB));

/** Whether sound that is sent can come: it plays, is on, and waits for nothing. */
const sounds = (context: LevelContext) =>
  context.status === "playing" && context.sonification && !context.liveWaiting;

/** See the module's comment. */
export class LevelClock {
  #context = NOTHING;
  #shown: ShownLevel = { reading: { kind: "stopped" }, mark: "none" };
  /** When the number shown was taken, and since when it is another one. */
  #numberAt = 0;
  #differs: number | null = null;
  #samples: {
    readonly at: number;
    readonly peak: readonly [number, number];
  }[] = [];
  /** Since when this sound can be heard. */
  #since = 0;
  /** The first and the last frame of this sound that was not silent. */
  #firstHeard: number | null = null;
  #lastHeard: number | null = null;
  #lastFrame = 0;
  #position = Number.NaN;
  #moved = 0;
  #looked = 0;
  #limited: number | null = null;
  /** When the volume changed, until the limiting of the old volume has ended. */
  #lettingGo: number | null = null;
  /** The next playback is another sound, so the mark goes when it starts. */
  #another = false;
  #bar = { db: Number.NEGATIVE_INFINITY, at: 0 };
  readonly #readers = new Set<() => void>();
  readonly #bars = new Set<() => void>();

  /** What is shown; the same object until something changes. */
  readonly shown = (): ShownLevel => this.#shown;

  /** Calls `reader` after each change of {@link shown}; returns a function that stops it. */
  readonly subscribe = (reader: () => void): (() => void) => {
    this.#readers.add(reader);
    return () => {
      this.#readers.delete(reader);
    };
  };

  /** Calls `bar` after each frame; returns a function that stops it. */
  onFrame(bar: () => void): () => void {
    this.#bars.add(bar);
    return () => {
      this.#bars.delete(bar);
    };
  }

  /** Takes a frame that came at `now`. */
  frame({ peak, limiting, last, positionS }: MeterFrame, now: number): void {
    if (last) {
      // It empties the bar and says no more than that: it can come after the anchor of a
      // stream that has just begun to wait, or before the one that says "paused".
      this.#samples = [];
      this.#bar = { db: Number.NEGATIVE_INFINITY, at: now };
    } else {
      this.#lastFrame = now;
      const moves = positionS !== this.#position;
      if (moves) this.#moved = now;
      this.#position = positionS;
      this.#samples.push({ at: now, peak });
      const loudest = Math.max(...peak);
      if (sounds(this.#context) && loudest >= SILENT) {
        this.#firstHeard ??= now;
        this.#lastHeard = now;
      }
      if (
        !limiting ||
        (this.#lettingGo !== null && now - this.#lettingGo >= LET_GO_S)
      ) {
        this.#lettingGo = null;
      }
      // A device that has stalled repeats its last window, and so its limiting.
      if (limiting && moves && this.#lettingGo === null) this.#limited = now;
      this.#bar = { db: Math.max(this.#fallen(now), toDb(loudest)), at: now };
      this.#look(now);
    }
    for (const bar of this.#bars) bar();
  }

  /** Takes what the app knows at `now`. */
  update(next: LevelContext, now: number): void {
    const before = this.#context;
    this.#context = next;
    const other =
      next.sound !== before.sound || next.liveStream !== before.liveStream;
    if (other || next.status === "stopped") this.#another = true;
    if (next.status === "playing" && this.#another) {
      this.#another = false;
      this.#limited = null;
      if (other) this.#restart(now);
    }
    if (sounds(next) && !sounds(before)) this.#restart(now);
    this.#look(now);
  }

  /** The volume has changed: whether that sound is limited shows from now on. */
  volumeChanged(now: number): void {
    this.#limited = null;
    this.#lettingGo = now;
    this.#look(now);
  }

  /** Looks again at `now`; for what shows without a frame, such as that none comes. */
  tick(now: number): void {
    this.#look(now);
  }

  /** How full the bar is at `now`, 0 to 1. */
  barAt(now: number): number {
    return this.#shown.reading.kind === "level"
      ? fractionOf(this.#fallen(now))
      : 0;
  }

  /** How full a bar is that moves only together with the number. */
  get stillBar(): number {
    const { reading } = this.#shown;
    return reading.kind === "level" ? fractionOf(reading.db) : 0;
  }

  /** The answer for a question asked at `now`. */
  ask(now: number): LevelAnswer {
    const reading = this.#read(now);
    const [left, right] = this.#peaks(now);
    return {
      reading,
      mark: this.#markAt(now),
      side: left < SILENT ? "right" : right < SILENT ? "left" : "both",
      silentS: Math.floor(now - Math.max(this.#lastHeard ?? 0, this.#since)),
      live: this.#context.liveStream !== null,
    };
  }

  /** Another sound, or the same one again: nothing from before counts. */
  #restart(now: number): void {
    this.#since = now;
    this.#samples = [];
    this.#firstHeard = null;
    this.#lastHeard = null;
  }

  #fallen(now: number): number {
    return this.#bar.db - FALL_DB_PER_S * Math.max(0, now - this.#bar.at);
  }

  /** Each channel's highest peak of the last {@link WINDOW_S}. */
  #peaks(now: number): readonly [number, number] {
    const recent = this.#samples.filter(({ at }) => at > now - WINDOW_S);
    return [
      Math.max(0, ...recent.map(({ peak }) => peak[0])),
      Math.max(0, ...recent.map(({ peak }) => peak[1])),
    ];
  }

  #markAt(now: number): LimitMark {
    if (this.#limited === null) return "none";
    return sounds(this.#context) && now - this.#limited < WINDOW_S
      ? "now"
      : "earlier";
  }

  #read(now: number): Reading {
    const { status, sonification, liveStream, liveWaiting, loaded, quiet } =
      this.#context;
    if (status !== "playing") return { kind: "stopped" };
    if (!sonification) return { kind: "off" };
    // The data has come once a Score is loaded: only its first words are waited for then.
    if (liveWaiting) return { kind: loaded ? "starting" : "waiting" };
    const settled =
      this.#firstHeard !== null && now - this.#firstHeard >= SETTLE_S;
    if (!settled && now - this.#since < WINDOW_S) return { kind: "starting" };
    if (this.#lost(now)) return { kind: "none" };
    // Without a frame nothing is known yet, which is not silence.
    if (!this.#samples.some(({ at }) => at > now - WINDOW_S)) {
      return this.#shown.reading;
    }
    const peak = Math.max(...this.#peaks(now));
    if (peak < SILENT) {
      return { kind: liveStream !== null && quiet ? "no-data" : "silent" };
    }
    const db = toDb(peak);
    return db < LEVEL_FLOOR_DB
      ? { kind: "low" }
      : // Never −0, which a formatter writes as such.
        { kind: "level", db: Math.round(db) + 0 };
  }

  /**
   * Whether the output no longer takes sound. The app core then repeats the last level and
   * the last position, frame after frame, as nothing tells it either. A live stream whose
   * data has all been heard stands still too, but in silence.
   */
  #lost(now: number): boolean {
    if (now - Math.max(this.#lastFrame, this.#since) >= LOST_S) return true;
    const latest = this.#samples.at(-1)?.peak ?? [0, 0];
    return (
      now - Math.max(this.#moved, this.#since) >= LOST_S &&
      (this.#context.liveStream === null || Math.max(...latest) >= SILENT)
    );
  }

  #look(now: number): void {
    if (now - this.#looked > HELD_UP_S) {
      // The page did not run, so the frames that came meanwhile are still to be read.
      this.#lastFrame = Math.max(this.#lastFrame, now);
      this.#moved = Math.max(this.#moved, now);
    }
    this.#looked = now;
    this.#samples = this.#samples.filter(({ at }) => at > now - WINDOW_S);
    let reading = this.#read(now);
    const before = this.#shown.reading;
    if (reading.kind === "level" && before.kind === "level") {
      if (reading.db === before.db) {
        this.#differs = null;
      } else {
        this.#differs ??= now;
        const due =
          now - this.#numberAt >= WINDOW_S && now - this.#differs >= RISE_S;
        if (!due) reading = before;
      }
    }
    const mark = this.#markAt(now);
    const same =
      reading.kind === before.kind &&
      (reading.kind !== "level" ||
        before.kind !== "level" ||
        reading.db === before.db);
    if (same && mark === this.#shown.mark) return;
    if (!same) {
      // The first number after silence can be the attack of a note too, so it may be put
      // right once; one after "Starting" has settled.
      const settled = before.kind === "level" || before.kind === "starting";
      this.#numberAt = settled ? now : now - WINDOW_S;
      this.#differs = null;
    }
    this.#shown = { reading: same ? before : reading, mark };
    for (const reader of this.#readers) reader();
  }
}

/**
 * Draws the bar with `draw`, which takes how full it is (0 to 1): on every animation frame
 * while it is above its floor, and never while nothing moves (DL-P09). With reduced motion
 * it changes only together with the number (design-language §9). Returns a function that
 * stops it.
 */
export function followLevel(
  clock: LevelClock,
  draw: (fraction: number) => void,
): () => void {
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
  const now = () => performance.now() / 1000;
  let frame = 0;
  const rest = (fraction: number) => {
    cancelAnimationFrame(frame);
    frame = 0;
    draw(fraction);
  };
  const step = () => {
    frame = 0;
    const fraction = clock.barAt(now());
    draw(fraction);
    if (fraction > 0) frame = requestAnimationFrame(step);
  };
  const wake = () => {
    if (!reduced.matches && frame === 0 && clock.barAt(now()) > 0) {
      frame = requestAnimationFrame(step);
    }
  };
  const settle = () => {
    if (reduced.matches) rest(clock.stillBar);
    else if (clock.barAt(now()) > 0) wake();
    else rest(0);
  };
  const stops = [clock.onFrame(wake), clock.subscribe(settle)];
  reduced.addEventListener("change", settle);
  settle();
  return () => {
    for (const stop of stops) stop();
    reduced.removeEventListener("change", settle);
    cancelAnimationFrame(frame);
  };
}
