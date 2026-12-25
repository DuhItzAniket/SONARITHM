// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { CompileReport, DiagnosticInfo } from "@sonarithm/ipc";

import { detailOf } from "./speech.ts";
import type { Recompiled, SpecStore } from "./store.ts";

/**
 * The applied spec compiled again when a chart's corrections change (ADR-0017 "Chart points
 * and edits", F-246), so Play gives the corrected values.
 */

/**
 * How long corrections must rest before the compile: longer than the usual half second
 * before a held key repeats, so a held Undo compiles once. Play does not wait for it.
 */
export const CORRECTIONS_QUIET_MS = 600;

/** Whether the spec `text` reads the open dataset `id`. */
export function readsDataset(text: string | null, id: string): boolean {
  if (text === null) return false;
  try {
    const spec = JSON.parse(text) as {
      data?: { source?: { kind?: unknown; id?: unknown } | null } | null;
    } | null;
    const source = spec?.data?.source;
    return source?.kind === "dataset" && source.id === id;
  } catch {
    return false;
  }
}

/** One compile at the end of a burst of requests, never two at a time. */
export class Recompiler<T> {
  private timer: ReturnType<typeof setTimeout> | null = null;
  private asked = 0;
  private running: Promise<void> = Promise.resolve();
  private readonly compile: () => Promise<T>;
  private readonly done: (result: T) => void;
  private readonly quietMs: number;

  /** `done` gets the result of a compile that nothing newer has replaced. */
  constructor(
    compile: () => Promise<T>,
    done: (result: T) => void,
    quietMs: number = CORRECTIONS_QUIET_MS,
  ) {
    this.compile = compile;
    this.done = done;
    this.quietMs = quietMs;
  }

  /** Asks for a compile once no other request has come for the quiet time. */
  request(): void {
    this.asked += 1;
    this.stopTimer();
    this.timer = setTimeout(() => {
      void this.run();
    }, this.quietMs);
  }

  /** Runs a waiting compile now; resolves when none is waiting or running. */
  settle(): Promise<void> {
    return this.timer === null ? this.running : this.run();
  }

  /** Drops a waiting compile, and the result of a running one. */
  cancel(): void {
    this.asked += 1;
    this.stopTimer();
  }

  private stopTimer(): void {
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
  }

  private run(): Promise<void> {
    this.stopTimer();
    const wanted = this.asked;
    this.running = this.running.then(async () => {
      // A newer request has its own run.
      if (wanted !== this.asked) return;
      const result = await this.compile();
      if (wanted === this.asked) this.done(result);
    });
    return this.running;
  }
}

/**
 * Compiles `store`'s applied spec again on request and gives each result to `say`. A result
 * that is replaced before it is said keeps its place: the next one is compared with the
 * compile before both, so a warning that came with the first is still new.
 */
export function specRecompiler(
  store: Pick<SpecStore, "compileAgain">,
  say: (result: Recompiled) => void,
): Recompiler<Recompiled | null> {
  let unsaid: { readonly before: CompileReport | null } | null = null;
  return new Recompiler(
    async () => {
      const result = await store.compileAgain();
      if (result?.kind !== "compiled") return result;
      unsaid ??= { before: result.before };
      return { ...result, before: unsaid.before };
    },
    (result) => {
      if (result === null) return;
      // A failure changes nothing that plays: the next compile has the same one before it.
      unsaid = null;
      say(result);
    },
  );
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

/**
 * What is said after the compile: nothing when it succeeds without a new warning; new
 * warnings; or a failure, and that playback still has the old values. `loaded` is whether
 * there is a Score to play.
 */
export function recompileSpeech(
  t: Localizer,
  result: Recompiled,
  loaded: boolean,
): { readonly text: string; readonly assertive: boolean } | null {
  if (result.kind === "compiled" && result.report.ok) {
    const added = newWarnings(result.before, result.report);
    const [first] = added;
    return first === undefined
      ? null
      : {
          text: t.format("ui-recompile-warnings", {
            count: { number: added.length },
            detail: detailOf(first),
          }),
          assertive: false,
        };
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
