// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { CompileReport, DiagnosticInfo } from "@sonarithm/ipc";

import { detailOf } from "./speech.ts";
import type { Recompiled, SpecStore } from "./store.ts";

/**
 * The applied spec compiled again when a chart's corrections change (ADR-0017 "Chart points
 * and edits", F-246), so Play gives the corrected values. While a live stream is monitored
 * it waits, since a compile would end the monitoring.
 */

/**
 * How long corrections must rest before the compile: longer than the usual half second
 * before a held key repeats, so a held Undo compiles once. Play does not wait for it.
 */
export const CORRECTIONS_QUIET_MS = 600;

/** The ID of the open dataset the spec `text` reads; `null` for another source. */
export function datasetRead(text: string | null): string | null {
  if (text === null) return null;
  try {
    const spec = JSON.parse(text) as {
      data?: { source?: { kind?: unknown; id?: unknown } | null } | null;
    } | null;
    const source = spec?.data?.source;
    return source?.kind === "dataset" && typeof source.id === "string"
      ? source.id
      : null;
  } catch {
    return null;
  }
}

/** Whether the spec `text` reads the open dataset `id`. */
export function readsDataset(text: string | null, id: string): boolean {
  return datasetRead(text) === id;
}

/** When a {@link Recompiler} may compile, and what is told when it may not. */
export interface Hold {
  /** Whether a compile must wait now, for `resume`. */
  readonly held: () => boolean;
  /** Called each time a compile finds that it must wait. */
  readonly onHeld: () => void;
  /** Called when everything asked for is dropped: nothing remembered of it may be used. */
  readonly onCancel: () => void;
}

/** One compile at the end of a burst of requests, never two at a time. */
export class Recompiler<T> {
  private timer: ReturnType<typeof setTimeout> | null = null;
  private asked = 0;
  private cancelled = 0;
  private waiting = false;
  private running: Promise<void> = Promise.resolve();
  private readonly compile: () => Promise<T>;
  private readonly done: (result: T, replaced: boolean) => void;
  private readonly hold: Hold | null;

  /**
   * `done` gets each result, unless it was cancelled, and whether a newer request has
   * replaced it.
   */
  constructor(
    compile: () => Promise<T>,
    done: (result: T, replaced: boolean) => void,
    hold: Hold | null = null,
  ) {
    this.compile = compile;
    this.done = done;
    this.hold = hold;
  }

  /** Asks for a compile once no other request has come for the quiet time. */
  request(): void {
    this.asked += 1;
    this.startTimer();
  }

  /**
   * Asks again for a compile that had to wait, now that it may go on; without one, does
   * nothing. It rests for the quiet time too.
   */
  resume(): void {
    if (this.waiting) this.startTimer();
  }

  /** Runs a resting compile now; resolves when none is resting or running. */
  settle(): Promise<void> {
    return this.timer === null ? this.running : this.run();
  }

  /** Whether a compile rests or waits, so that dropping it would lose something. */
  due(): boolean {
    return this.timer !== null || this.waiting;
  }

  /** Drops a compile that rests or waits, and the result of a running one. */
  cancel(): void {
    this.asked += 1;
    this.cancelled += 1;
    this.waiting = false;
    this.stopTimer();
    this.hold?.onCancel();
  }

  private startTimer(): void {
    this.stopTimer();
    this.timer = setTimeout(() => {
      void this.run();
    }, CORRECTIONS_QUIET_MS);
  }

  private stopTimer(): void {
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
  }

  private run(): Promise<void> {
    this.stopTimer();
    const wanted = this.asked;
    const { cancelled } = this;
    this.running = this.running.then(async () => {
      // A newer request has its own run.
      if (wanted !== this.asked) return;
      this.waiting = this.hold?.held() === true;
      if (this.waiting) {
        this.hold?.onHeld();
        return;
      }
      const result = await this.compile();
      if (cancelled === this.cancelled)
        this.done(result, wanted !== this.asked);
    });
    return this.running;
  }
}

/** What the app is doing, which decides when a compile may run and what is said of it. */
export interface Situation {
  /** Whether playback plays now: a new Score pauses it. */
  readonly playing: () => boolean;
  /** Whether a live stream is monitored: a compile would end that. */
  readonly monitoring: () => boolean;
  /** Whether the session is being replaced or closed: a compile could read the next one. */
  readonly leaving: () => boolean;
}

/**
 * What a compile is for: a chart's `corrections`, or another `change` outside the spec, such
 * as a file that was relinked or a project folder that its SoundFonts are read from.
 */
export type RecompileCause = "corrections" | "change";

/** What there is to say about the compiles after corrections and other changes. */
export type RecompileNews = { readonly cause: RecompileCause } &
  /** The corrections wait until the live stream is no longer monitored. */
  (
    | { readonly kind: "held" }
    /** A newer correction replaced the result, but its compile had paused playback. */
    | { readonly kind: "paused" }
    | {
        readonly kind: "done";
        readonly result: Recompiled;
        /** Whether the compile paused playback. */
        readonly paused: boolean;
      }
  );

/** A compile's result, and whether it paused playback. */
interface Made {
  readonly result: Recompiled;
  readonly paused: boolean;
}

/** {@link specRecompiler}: a {@link Recompiler} that knows what each compile is for. */
export interface SpecRecompiler {
  /** Asks for a compile, by default for corrections ({@link Recompiler.request}). */
  request(cause?: RecompileCause): void;
  resume(): void;
  settle(): Promise<void>;
  cancel(): void;
  /**
   * Drops what is due, as `cancel` does, and returns what asks for it again, for a caller
   * that then finds the old spec is staying.
   */
  drop(): () => void;
}

/**
 * Compiles `store`'s applied spec again on request and tells `say`. A result that is
 * replaced before it is said keeps its place: the next one is compared with the compile
 * before both, so a warning that came with the first is still new. Nothing is kept past
 * `cancel`: what follows is another project's. A burst with a correction in it is about the
 * corrections, whatever else changed.
 */
export function specRecompiler(
  store: Pick<SpecStore, "compileAgain">,
  now: Situation,
  say: (news: RecompileNews) => void,
): SpecRecompiler {
  let unsaid: { readonly before: CompileReport | null } | null = null;
  // Whether the wait has been said: once, until a compile runs.
  let told = false;
  let cause: RecompileCause = "change";
  const own = new Recompiler<Made | null>(
    async () => {
      told = false;
      const playing = now.playing();
      const result = await store.compileAgain();
      if (result === null) return null;
      if (result.kind === "failed") return { result, paused: false };
      return {
        result,
        // A failed compile leaves the Score that plays.
        paused: playing && result.report.ok,
      };
    },
    (made, replaced) => {
      if (made === null) return;
      const { result, paused } = made;
      const about = cause;
      if (!replaced) cause = "change";
      if (replaced) {
        if (result.kind === "compiled") unsaid ??= { before: result.before };
        if (paused) say({ kind: "paused", cause });
        return;
      }
      if (result.kind === "failed") {
        say({ kind: "done", cause: about, result, paused });
        return;
      }
      const before = unsaid === null ? result.before : unsaid.before;
      // A failure says no warnings: one that waits to be said waits on.
      if (result.report.ok) unsaid = null;
      say({
        kind: "done",
        cause: about,
        result: { ...result, before },
        paused,
      });
    },
    {
      held: () => now.leaving() || now.monitoring(),
      onHeld: () => {
        if (told || now.leaving()) return;
        told = true;
        say({ kind: "held", cause });
      },
      onCancel: () => {
        unsaid = null;
        told = false;
        cause = "change";
      },
    },
  );
  const request = (why: RecompileCause = "corrections") => {
    if (why === "corrections") cause = why;
    own.request();
  };
  return {
    request,
    resume: () => {
      own.resume();
    },
    settle: () => own.settle(),
    cancel: () => {
      own.cancel();
    },
    drop: () => {
      const why = own.due() ? cause : null;
      own.cancel();
      return () => {
        if (why !== null) request(why);
      };
    },
  };
}

/** The warnings of `next` that `before` did not have, by code and place. */
export function newWarnings(
  before: CompileReport | null,
  next: CompileReport,
): readonly DiagnosticInfo[] {
  const key = (d: DiagnosticInfo) => `${d.code} ${d.pointer ?? ""}`;
  const known = new Map<string, number>();
  for (const d of before?.diagnostics ?? []) {
    known.set(key(d), (known.get(key(d)) ?? 0) + 1);
  }
  return next.diagnostics.filter((d) => {
    if (d.severity !== "warning") return false;
    const left = known.get(key(d)) ?? 0;
    known.set(key(d), left - 1);
    return left <= 0;
  });
}

/** The pause and the new warnings of a compile that made a Score; `null` for neither. */
function successSpeech(
  t: Localizer,
  result: Extract<Recompiled, { kind: "compiled" }>,
  paused: boolean,
): string | null {
  const added = newWarnings(result.before, result.report);
  const [first] = added;
  // One announcement: a second polite one at once would replace the first.
  const parts = [
    ...(paused ? [t.format("ui-recompile-paused")] : []),
    ...(first === undefined
      ? []
      : [
          t.format("ui-recompile-warnings", {
            count: { number: added.length },
            detail: detailOf(first),
          }),
        ]),
  ];
  return parts.length === 0 ? null : parts.join(" ");
}

/**
 * What is said of a compile after another change than corrections: only that it waits, or
 * that it paused playback. The app core says what is wrong with a SoundFont itself, and the
 * Diagnostics tab lists the rest.
 */
function changeSpeech(t: Localizer, news: RecompileNews): string | null {
  if (news.kind === "held") return t.format("ui-recompile-held-change");
  return news.kind === "paused" || news.paused
    ? t.format("ui-recompile-paused-change")
    : null;
}

/**
 * What is said of a compile after corrections. Politely: that it waits for live monitoring
 * to end, that it paused playback, and new warnings; nothing for any other success.
 * Assertively: a failure, and that playback still has the old values. `loaded` is whether
 * there is a Score to play.
 */
export function recompileSpeech(
  t: Localizer,
  news: RecompileNews,
  loaded: boolean,
): { readonly text: string; readonly assertive: boolean } | null {
  if (news.cause === "change") {
    const text = changeSpeech(t, news);
    return text === null ? null : { text, assertive: false };
  }
  if (news.kind !== "done") {
    return {
      text: t.format(
        news.kind === "held" ? "ui-recompile-held" : "ui-recompile-paused",
      ),
      assertive: false,
    };
  }
  const { result } = news;
  if (result.kind === "compiled" && result.report.ok) {
    const text = successSpeech(t, result, news.paused);
    return text === null ? null : { text, assertive: false };
  }
  let cause: string;
  if (result.kind === "compiled") {
    const first = result.report.diagnostics.find((d) => d.severity === "error");
    cause = first === undefined ? "" : detailOf(first);
  } else {
    cause = result.error.message;
  }
  return {
    text: t.format(
      loaded ? "ui-recompile-failed" : "ui-recompile-failed-no-score",
      { cause },
    ),
    assertive: true,
  };
}
