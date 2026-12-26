// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * The playhead clock (B04-T04; 06 §9): the UI extrapolates the heard position every animation
 * frame from the app core's clock anchors, so no IPC message is needed per frame.
 *
 * An anchor gives the engine's position when it was sent. It arrives a few milliseconds
 * later (F-041: about 2 ms for Channel messages), and a late arrival would make a naive
 * extrapolation lag by the delay. While nothing changes (same speed, still playing, no
 * seek), every anchor describes the same line, so the clock keeps the line that predicts
 * the furthest position: the least-delayed anchor's (a minimum-delay filter). A change (a
 * new status, speed or a jump) starts a new line.
 *
 * The engine's position runs ahead of what is heard by the output latency: the calibrated
 * offset of the device where one exists (ADR-0016, F-033), else the backend's estimate.
 * The heard position is the engine's minus the latency times the speed.
 */

/** What the clock needs from an anchor (the IPC `ClockAnchor`'s transport). */
export interface PlayheadAnchor {
  /** The engine's position in seconds. */
  readonly positionS: number;
  readonly speed: number;
  readonly playing: boolean;
  /** The part that repeats, if any: at its end the position goes back to its start. */
  readonly loop?: { readonly startS: number; readonly endS: number } | null;
}

/** Whether two anchors repeat the same part. */
function sameLoop(a: PlayheadAnchor["loop"], b: PlayheadAnchor["loop"]) {
  return a?.startS === b?.startS && a?.endS === b?.endS;
}

/**
 * How far behind the current line a new anchor may fall and still count as a late copy of
 * it, in seconds of position: well above IPC delays (milliseconds, F-041), well below a
 * seek anyone would make. Anything further back is a jump, such as a backward seek.
 */
const JUMP_S = 0.05;

/**
 * Extrapolates the heard position from anchors. Times are in seconds on one monotonic
 * clock of the caller's choice (`performance.now() / 1000` in the UI).
 */
export class PlayheadClock {
  #anchor: PlayheadAnchor | null = null;
  #at = 0;
  readonly #listeners = new Set<() => void>();

  /** Takes an anchor received at `receivedAtS`. */
  update(anchor: PlayheadAnchor, receivedAtS: number): void {
    const current = this.#anchor;
    if (
      current !== null &&
      current.playing &&
      anchor.playing &&
      current.speed === anchor.speed &&
      sameLoop(current.loop, anchor.loop)
    ) {
      const predicted = this.#placeAt(receivedAtS, 0);
      const lead = anchor.positionS - predicted;
      // Within the same run, an anchor that predicts no further than the current line
      // arrived later than the one that set it: keep the line.
      if (lead <= 0 && lead > -JUMP_S) {
        return;
      }
    }
    this.#anchor = anchor;
    this.#at = receivedAtS;
    for (const listener of this.#listeners) listener();
  }

  /** Calls `listener` after each change of the line; returns a function that stops it. */
  listen(listener: () => void): () => void {
    this.#listeners.add(listener);
    return () => {
      this.#listeners.delete(listener);
    };
  }

  /** Whether an anchor has been taken yet. */
  get known(): boolean {
    return this.#anchor !== null;
  }

  /** The position at `nowS`, `behindS` seconds of playback behind the engine's. */
  #placeAt(nowS: number, behindS: number): number {
    const anchor = this.#anchor;
    if (anchor === null) return 0;
    if (!anchor.playing) return anchor.positionS;
    const position =
      anchor.positionS +
      (Math.max(0, nowS - this.#at) - behindS) * anchor.speed;
    const loop = anchor.loop;
    const length = loop ? loop.endS - loop.startS : 0;
    // Playback that is inside the part goes round in it; past its end, it plays on.
    if (loop && length > 0 && anchor.positionS < loop.endS) {
      if (position >= loop.endS) {
        return loop.startS + ((position - loop.endS) % length);
      }
    }
    return Math.max(0, position);
  }

  /**
   * The heard position at `nowS`, `latencyS` being the device's output latency (its
   * calibrated offset, else the backend's estimate; 0 if unknown). Never below 0.
   */
  positionAt(nowS: number, latencyS: number): number {
    return this.#placeAt(nowS, latencyS);
  }

  /** Whether the position moves (an anchor said playing). */
  get playing(): boolean {
    return this.#anchor?.playing ?? false;
  }
}

/**
 * Calls `draw` with the heard position on every animation frame while the clock plays, and
 * once after any other change, so nothing runs while nothing moves (DL-P09). `redraw` draws
 * at once, for a change the clock does not know (a new size, range or path).
 */
export function followPlayhead(
  clock: PlayheadClock,
  latencyS: () => number,
  draw: (positionS: number) => void,
): { readonly redraw: () => void; readonly stop: () => void } {
  let frame = 0;
  const step = () => {
    frame = 0;
    draw(clock.positionAt(performance.now() / 1000, latencyS()));
    if (clock.playing) wake();
  };
  const wake = () => {
    if (frame === 0) frame = requestAnimationFrame(step);
  };
  const unlisten = clock.listen(wake);
  wake();
  return {
    redraw: () => {
      cancelAnimationFrame(frame);
      step();
    },
    stop: () => {
      unlisten();
      cancelAnimationFrame(frame);
    },
  };
}

/**
 * Which x value plays when (`playhead_map`, ADR-0017 §6): `t` in Score seconds, ascending,
 * and the x value there. Rows are placed by their rank, not by their x, so this is not a
 * straight line, and only the compile knows it.
 */
export interface PlayheadPath {
  readonly t: ArrayLike<number>;
  readonly x: ArrayLike<number>;
}

/**
 * The x value at Score time `timeS`: evenly between two entries, at the first before it and
 * at the last after it. `null` when the path has no entries, so there is nothing to show.
 */
export function placeOnPath(path: PlayheadPath, timeS: number): number | null {
  // The first entry after `timeS`.
  let low = 0;
  let high = path.t.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((path.t[middle] ?? Number.POSITIVE_INFINITY) > timeS) high = middle;
    else low = middle + 1;
  }
  const after = path.x[low];
  const before = path.x[low - 1];
  if (before === undefined) return after ?? null;
  if (after === undefined) return before;
  const from = path.t[low - 1] ?? timeS;
  const to = path.t[low] ?? timeS;
  return before + ((after - before) * (timeS - from)) / (to - from);
}
