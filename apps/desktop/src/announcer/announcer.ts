// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { AnnouncerRoute } from "@sonarithm/ipc";

/** Text for the screen reader (08 §4). */
export interface Announcement {
  readonly text: string;
  /** Errors, device loss and alarms only; everything else is polite (08 §4). */
  readonly assertive: boolean;
  /**
   * Says that something was refused, failed or is missing, though politely: it is spoken
   * while speech is off, as the app core's errors are (keyboard §5.5; INFER, OD-30).
   * Assertive texts always are.
   */
  readonly error?: boolean;
  /**
   * For an announcement that updates on every keystroke, its live kind: consecutive ones
   * of the same kind replace each other in the history (keyboard §9.1). Unset for the
   * rest, which are each kept.
   */
  readonly live?: string;
  /**
   * The next command makes it stale (keyboard §9.1: navigation, responses, earcon text;
   * the app core's `interrupt`), so a newer passing one replaces it while it waits. Any
   * text with a {@link live} kind is passing. The rest are messages (results, warnings,
   * failures, status): none is lost while it waits.
   */
  readonly passing?: boolean;
  /**
   * It would disturb listening, such as a step of the tutorial: the app core says when
   * nothing sounds and it may be said (ADR-0017 "Announcements from the UI"). Only the
   * announcer of the feed knows it ({@link logged}); never for errors or results.
   */
  readonly afterSound?: boolean;
}

/**
 * The one announcer interface both OD-05 routes sit behind (B03-T04, OD-15 condition 2).
 * Announcing never moves focus (A11Y-17).
 */
export interface Announcer {
  announce(announcement: Announcement): void;
}

/** A live region's politeness. */
export type Politeness = "polite" | "assertive";

/** Where the live-region route writes: one region per politeness. */
export interface LiveRegionSink {
  set(politeness: Politeness, text: string): void;
}

/** Runs `run` after the clear has reached the accessibility tree; returns a cancel. */
export type Schedule = (run: () => void) => () => void;

/**
 * How long a region stays empty before the new text: long enough for NVDA (A02, F-046).
 * A message stays at least as long before the region is cleared for the next text.
 */
export const CLEAR_MS = 50;

const defaultSchedule: Schedule = (run) => {
  const id = setTimeout(run, CLEAR_MS);
  return () => {
    clearTimeout(id);
  };
};

/** Puts two texts spoken together into one, `first` before `rest`. */
export type Join = (first: string, rest: string) => string;

/** One text on its way to the screen reader. */
interface Waiting {
  readonly text: string;
  readonly passing: boolean;
}

/**
 * What waits after `next` arrives, by the app core's queue policy (keyboard §9.1):
 * a passing text replaces the passing one that waits, so a held arrow key builds no
 * backlog, and it goes first; messages follow in their order, and none is dropped. A
 * message that `next` repeats, alone or as its beginning, is said once.
 */
function queued(
  waiting: readonly Waiting[],
  next: Waiting,
): readonly Waiting[] {
  const messages = waiting.filter((w) => !w.passing);
  if (next.passing) return [next, ...messages];
  const repeats = (w: Waiting) =>
    !w.passing && `${next.text} `.startsWith(`${w.text} `);
  return [...waiting.filter((w) => !repeats(w)), next];
}

/**
 * Collects the texts of one politeness and hands them on as one. `clear` runs when a text
 * starts to wait, `set` a moment later with everything that waited. A message just handed
 * on is left for as long again before the next `clear`, so it is not wiped before the
 * accessibility tree has it.
 */
function collector(
  route: { readonly clear: () => void; readonly set: (said: Waiting) => void },
  join: Join,
  schedule: Schedule,
): (next: Waiting) => void {
  let waiting: readonly Waiting[] = [];
  let cancel: (() => void) | null = null;
  let holding = false;
  const wait = () => {
    cancel?.();
    route.clear();
    cancel = schedule(() => {
      cancel = null;
      const said = {
        text: waiting.map((w) => w.text).reduce(join),
        passing: waiting.every((w) => w.passing),
      };
      waiting = [];
      if (!said.passing) {
        holding = true;
        schedule(() => {
          holding = false;
          if (waiting.length > 0) wait();
        });
      }
      route.set(said);
    });
  };
  return (next) => {
    waiting = queued(waiting, next);
    if (!holding) wait();
  };
}

/** Collects announcements per politeness, for either route. */
function collected(
  route: (politeness: Politeness) => Parameters<typeof collector>[0],
  join: Join,
  schedule: Schedule,
): Announcer {
  const add = {
    polite: collector(route("polite"), join, schedule),
    assertive: collector(route("assertive"), join, schedule),
  };
  return {
    announce({ text, assertive, live, passing }) {
      add[assertive ? "assertive" : "polite"]({
        text,
        // Errors and alarms are never replaced, whatever their class.
        passing: !assertive && (passing === true || live !== undefined),
      });
    },
  };
}

/**
 * The live-region route, the default (OD-05, provisional): a managed polite and assertive
 * pair. Each announcement clears its region and sets the text a moment later, so a
 * repeated message is spoken again (clear-then-set). Of the passing texts that arrive in
 * that moment only the latest is spoken; messages are all spoken, joined into one text.
 */
export function createLiveRegionAnnouncer(
  sink: LiveRegionSink,
  join: Join,
  schedule: Schedule = defaultSchedule,
): Announcer {
  return collected(
    (politeness) => ({
      clear: () => {
        sink.set(politeness, "");
      },
      set: ({ text }) => {
        sink.set(politeness, text);
      },
    }),
    join,
    schedule,
  );
}

/**
 * The host's native notification route: UI Automation on Windows (ADR-0025). It rejects
 * where the platform has none.
 */
export interface NativeAnnouncer {
  /** `passing`: a later notification may replace it (see {@link Announcement.passing}). */
  announce(text: string, assertive: boolean, passing: boolean): Promise<void>;
}

/** An announcer whose route follows the `speech.announcer` setting. */
export interface RoutedAnnouncer extends Announcer {
  setRoute(route: AnnouncerRoute): void;
  readonly route: AnnouncerRoute;
}

/**
 * The announcer the app uses: the route is chosen here, in shared code, and the host only
 * makes the platform call. The native route falls back to live regions when there is no
 * native announcer or the call fails, so nothing is ever lost (A11Y-17). Texts are
 * collected for the native route as for live regions, and the host asks the screen reader
 * to deliver every message and only the latest passing text (08 §4).
 */
export function createRoutedAnnouncer(options: {
  readonly live: Announcer;
  readonly native: NativeAnnouncer | null;
  readonly join: Join;
  readonly schedule?: Schedule;
  readonly route?: AnnouncerRoute;
  readonly onFallback?: (error: unknown) => void;
}): RoutedAnnouncer {
  let route: AnnouncerRoute = options.route ?? "liveRegion";
  const { native, live, join, schedule = defaultSchedule } = options;
  const nativeAnnouncer =
    native === null
      ? null
      : collected(
          (politeness) => ({
            clear: () => undefined,
            set: ({ text, passing }) => {
              const assertive = politeness === "assertive";
              native
                .announce(text, assertive, passing)
                .catch((error: unknown) => {
                  live.announce({ text, assertive, passing });
                  options.onFallback?.(error);
                });
            },
          }),
          join,
          schedule,
        );
  return {
    get route() {
      return route;
    },
    setRoute(next) {
      route = next;
    },
    announce(announcement) {
      const to = route === "native" ? nativeAnnouncer : null;
      (to ?? live).announce(announcement);
    },
  };
}
