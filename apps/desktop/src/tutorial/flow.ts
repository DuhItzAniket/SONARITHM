// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  TutorialData,
  TutorialSettings,
  TutorialStep,
} from "@sonarithm/ipc";

import type { Answer, Practice, PracticeStep } from "./practice.ts";
import { isPractice, nextSeed } from "./practice.ts";

/** Every step a settings file can name, in the order of the tutorial. */
const ORDER: readonly TutorialStep[] = [
  "level",
  "startStop",
  "highIsMore",
  "readValue",
  "move",
  "ask",
  "yourData",
];

/** The steps this version has. The others are built in later parts of B07-T01. */
export const STEPS: readonly TutorialStep[] = [
  "level",
  "startStop",
  "highIsMore",
  "readValue",
  "yourData",
];

/** The step to go on with: the one that was stored, or the next one this version has. */
export function stepFrom(stored: TutorialStep | null): TutorialStep {
  const from = stored === null ? 0 : ORDER.indexOf(stored);
  return ORDER.slice(from).find((step) => STEPS.includes(step)) ?? "yourData";
}

/** A step's place, from 1. */
export const placeOf = (step: TutorialStep): number => STEPS.indexOf(step) + 1;

/** What the tutorial has to say; the view puts it into words. */
export type TutorialSpeech =
  /** A step begins; `after` is the step that was just done, when that is worth a word. */
  | {
      readonly kind: "step";
      readonly step: TutorialStep;
      readonly after: TutorialStep | null;
      /** The round that begins with a step of practice; `null` while its data is away. */
      readonly practice: Practice | null;
    }
  /** Another round of the step begins, with other data. */
  | {
      readonly kind: "round" | "askAgain" | "feedback";
      readonly step: PracticeStep;
      readonly practice: Practice;
    }
  /** The first playback in a step of practice is over: where the answer goes. */
  | { readonly kind: "answerHint" }
  /** The first playback in the step about the level is over. */
  | { readonly kind: "levelHint" }
  | { readonly kind: "waiting" }
  | { readonly kind: "ended" }
  | { readonly kind: "refused" }
  | { readonly kind: "finished" };

export interface TutorialPort {
  /**
   * Asks about unsaved work, then opens the tutorial's `data`: the temperatures, from month
   * 1, or `null` when it is not open.
   */
  open(data: TutorialData): Promise<readonly number[] | null>;
  /** A random whole number of 32 bits: the first round of a step, so each time is another. */
  seed(): number;
  /** Stores where the person is. Nothing about how they did is stored. */
  save(tutorial: TutorialSettings): void;
  say(speech: TutorialSpeech): void;
}

export interface TutorialSnapshot {
  /** What the settings say; `null` until they are read. */
  readonly saved: TutorialSettings | null;
  /** The step the person is at in this session; `null` when the tutorial does not run. */
  readonly step: TutorialStep | null;
  /** The session holds something else than the tutorial's data. */
  readonly waiting: boolean;
  /** The round of a step of practice; `null` in the others and while its data is away. */
  readonly practice: Practice | null;
}

/**
 * The tutorial's steps (B07-T01; ADR-0017 "The tutorial"). A step knows that it is done from
 * the state of the app, never from a key, so a remapped key, the palette, a menu and the
 * mouse all count. It starts no sound and moves no focus.
 */
export class TutorialFlow {
  private state: TutorialSnapshot = {
    saved: null,
    step: null,
    waiting: false,
    practice: null,
  };
  private readonly listeners = new Set<() => void>();
  private port: TutorialPort;
  private opening = false;
  /** Whether the tutorial's data that is open is the year of the first steps. */
  private year = false;
  /** Whether the data was played in this step. */
  private played = false;
  private playing = false;
  /** Whether the playback that is ending came to its own end. */
  private ranOut = false;
  /** Whether this step has said what follows its first playback. */
  private hinted = false;

  constructor(port: TutorialPort) {
    this.port = port;
  }

  /** Replaces the constructor's port, as when a view renders again. */
  listen(port: TutorialPort): void {
    this.port = port;
  }

  /** For `useSyncExternalStore`. */
  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /** For `useSyncExternalStore`: stable between changes. */
  snapshot = (): TutorialSnapshot => this.state;

  /** Takes what the settings say at the start. */
  load(saved: TutorialSettings): void {
    if (this.state.saved === null) this.update({ saved });
  }

  /** Starts at the first step. */
  start(): Promise<boolean> {
    return this.open(stepFrom(null), null);
  }

  /** Goes on with the step the person was at, from its start. */
  resume(): Promise<boolean> {
    return this.open(
      this.state.step ?? stepFrom(this.state.saved?.step ?? null),
      null,
    );
  }

  /** The step's own button: it is done because the person says so. */
  done(): void {
    this.next(true);
  }

  skip(): void {
    this.next(false);
  }

  back(): void {
    const { step } = this.state;
    if (step === null) return;
    const before = STEPS[STEPS.indexOf(step) - 1];
    if (before !== undefined) this.go(before, null);
  }

  /**
   * The answer to the round's question, or `null` when it could not be read: then the
   * question is asked again. The answer is said beside what it was, and is stored nowhere.
   */
  answer(said: Answer | null): void {
    const { step, practice, waiting } = this.state;
    if (step === null || !isPractice(step) || waiting || this.opening) return;
    if (practice?.said !== null) return;
    const answered = { ...practice, said, again: said === null };
    this.update({ practice: answered });
    this.port.say({
      kind: said === null ? "askAgain" : "feedback",
      step,
      practice: answered,
    });
  }

  /** Another round of the step, with data that nobody has heard. */
  async another(): Promise<void> {
    const { step, practice, waiting } = this.state;
    if (step === null || !isPractice(step) || waiting || this.opening) return;
    if (practice === null || practice.said === null) return;
    const next = await this.round(nextSeed(practice.seed), practice.round + 1);
    // "End for now" while the data was opened.
    if (next === null || this.state.step !== step) return;
    this.update({ practice: next });
    this.port.say({ kind: "round", step, practice: next });
  }

  /** "End for now": the step is kept, and the tutorial is not offered by itself again. */
  end(): void {
    const { step } = this.state;
    if (step === null) return;
    this.store({ state: "ended", step });
    this.update({ step: null, waiting: false, practice: null });
    this.port.say({ kind: "ended" });
  }

  /** "Do not offer again". */
  refuse(): void {
    this.store({ state: "ended", step: this.state.saved?.step ?? null });
    this.port.say({ kind: "refused" });
  }

  /** Says the step again. */
  repeat(): void {
    const { step, waiting, practice } = this.state;
    if (step === null) return;
    if (waiting) {
      this.port.say({ kind: "waiting" });
    } else if (
      isPractice(step) &&
      practice !== null &&
      practice.said !== null
    ) {
      this.port.say({ kind: "feedback", step, practice });
    } else {
      this.port.say({ kind: "step", step, after: null, practice });
    }
  }

  /**
   * Whether the session holds the tutorial's data. `own` says that the person has just made
   * it their project, which the app core has said already. Opening data of one's own is what
   * the last step is about, so nothing is said there.
   */
  data(tutorial: boolean, own: boolean): void {
    const { step, waiting } = this.state;
    if (step === null || this.opening || waiting === !tutorial) return;
    this.update({ waiting: !tutorial, practice: null });
    if (!tutorial && !own && step !== "yourData") {
      this.port.say({ kind: "waiting" });
    }
  }

  /** The playback came to its own end (`playback_finished`). */
  finished(): void {
    this.ranOut = true;
  }

  /** What the app core says about the playback. */
  transport(playing: boolean): void {
    if (playing === this.playing) return;
    this.playing = playing;
    if (playing) {
      this.played = true;
      this.ranOut = false;
      return;
    }
    const { step, waiting, practice } = this.state;
    if (waiting || this.hinted) return;
    if (step === "level") {
      this.hinted = true;
      this.port.say({ kind: "levelHint" });
    } else if (practice?.said === null) {
      this.hinted = true;
      this.port.say({ kind: "answerHint" });
    }
  }

  /** Playback was stopped by the person, not paused. */
  stopped(): void {
    if (!this.ranOut) this.silenced();
  }

  /** "Stop all audio" has done its work, also when the data had ended before it. */
  silenced(): void {
    const { step, waiting } = this.state;
    if (step === "startStop" && !waiting && this.played) this.next(true);
  }

  private next(done: boolean): void {
    const { step } = this.state;
    if (step === null || this.opening) return;
    const after = STEPS[STEPS.indexOf(step) + 1];
    if (after !== undefined) {
      this.go(after, done ? step : null);
      return;
    }
    this.store({ state: "finished", step: null });
    this.update({ step: null, waiting: false, practice: null });
    this.port.say({ kind: "finished" });
  }

  /** Goes to another step, whose data is opened first if it is not there. */
  private go(step: TutorialStep, after: TutorialStep | null): void {
    // The person's own data is never replaced on the way: only "Continue" does that.
    if (this.state.waiting || !this.needs(step)) {
      if (!this.opening) this.begin(step, after, null);
      return;
    }
    void this.open(step, after);
  }

  /** Whether the step needs other data than what is open. */
  private needs(step: TutorialStep): boolean {
    return isPractice(step) || (step !== "yourData" && !this.year);
  }

  /** The step stays where it is until the data is open, so a failure changes nothing. */
  private async open(
    step: TutorialStep,
    after: TutorialStep | null,
  ): Promise<boolean> {
    if (this.opening) return false;
    const from = this.state.step;
    let practice: Practice | null = null;
    if (isPractice(step)) {
      practice = await this.round(this.port.seed(), 1);
      if (practice === null) return false;
    } else if ((await this.fetch("year")) === null) {
      return false;
    }
    // "End for now" while the data was opened.
    if (this.state.step !== from) return false;
    this.update({ waiting: false });
    this.begin(step, after, practice);
    return true;
  }

  /** Opens the data of one round. */
  private async round(seed: number, round: number): Promise<Practice | null> {
    const values = await this.fetch({ practice: { seed } });
    return values === null
      ? null
      : { seed, round, values, said: null, again: false };
  }

  private async fetch(data: TutorialData): Promise<readonly number[] | null> {
    this.opening = true;
    try {
      const values = await this.port.open(data);
      if (values !== null) this.year = data === "year";
      return values;
    } finally {
      this.opening = false;
    }
  }

  private begin(
    step: TutorialStep,
    after: TutorialStep | null,
    practice: Practice | null,
  ): void {
    this.played = this.playing;
    this.hinted = false;
    this.store({ state: "running", step });
    this.update({ step, practice });
    this.port.say({ kind: "step", step, after, practice });
  }

  private store(saved: TutorialSettings): void {
    this.update({ saved });
    this.port.save(saved);
  }

  private update(change: Partial<TutorialSnapshot>): void {
    this.state = { ...this.state, ...change };
    for (const listener of this.listeners) listener();
  }
}
