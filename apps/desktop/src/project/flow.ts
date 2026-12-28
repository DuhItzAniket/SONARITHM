// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  ProjectDatasetInfo,
  ProjectSummary,
  TutorialData,
} from "@sonarithm/ipc";

import { newData } from "./data.ts";
import type { SaveTarget } from "./model.ts";

/** The app core's code for a file that exists and may not be replaced unasked. */
const FILE_EXISTS = "SNR-APP-023";
/** Its code for a save with data nobody was asked about (RFC-0002 §15). */
const DATA_CHOICE = "SNR-APP-101";

/**
 * How long a question waits for the app core to describe the project. After that it is
 * asked about what is known, so a command that never ends cannot trap the user.
 */
export const CURRENT_WITHIN_MS = 2000;

/** What the flow needs from the app core; the adapter turns each into a command. */
export interface ProjectPort {
  /** The project now. */
  current(): Promise<ProjectSummary>;
  create(): Promise<ProjectSummary>;
  open(path: string): Promise<ProjectSummary>;
  openRecent(index: number): Promise<ProjectSummary>;
  /** The tutorial's project, which is built into the app. */
  tutorial(data: TutorialData): Promise<ProjectSummary>;
  /** Work an earlier session left, by its ID. */
  recover(id: number): Promise<ProjectSummary>;
  /** Records whether new data goes into the file; writes nothing. */
  chooseData(embed: boolean): Promise<ProjectSummary>;
  save(): Promise<ProjectSummary>;
  saveAs(
    path: string,
    options: { readonly embed: boolean; readonly overwrite: boolean },
  ): Promise<ProjectSummary>;
}

/** What the unsaved-changes question says, and so which answers it offers. */
export type Unsaved =
  /** Save, Don't save, Cancel. */
  | "changes"
  /** There is no spec, so nothing can be saved: Discard, Cancel. */
  | "noSpec"
  /** Only the Spec tab's unapplied edits would be lost: Discard, Cancel. */
  | "draftOnly";

/** A failure, and a key that tells repeated ones apart (so each is said). */
export interface SaveFailure {
  readonly text: string;
  readonly key: number;
}

/** What the flow is asking the user; one at a time. */
export type Prompt =
  | {
      readonly kind: "unsaved";
      readonly about: Unsaved;
      /** Whether the Spec tab has unapplied edits, which no save includes. */
      readonly draft: boolean;
    }
  | { readonly kind: "saveAs"; readonly failure: SaveFailure | null }
  /** Save has data that the project's file does not hold yet. */
  | { readonly kind: "data" }
  /** Over Save as, which stays open under it. */
  | { readonly kind: "replace"; readonly name: string };

export type UnsavedAnswer = "save" | "discard" | "cancel";

/** What the user filled in to save. */
export interface SaveRequest extends SaveTarget {
  readonly embed: boolean;
}

/** What happened, to be said once. */
export type Outcome =
  | { readonly kind: "created"; readonly project: ProjectSummary }
  | { readonly kind: "opened"; readonly project: ProjectSummary }
  | { readonly kind: "recovered"; readonly project: ProjectSummary }
  | {
      readonly kind: "saved";
      readonly project: ProjectSummary;
      readonly draft: boolean;
      /** Data the file holds since this save, which no question named before it. */
      readonly added: readonly ProjectDatasetInfo[];
    }
  | { readonly kind: "noSpec" }
  /** The window cannot close while a question is open. */
  | { readonly kind: "answerFirst" }
  | {
      readonly kind:
        "saveFailed" | "openFailed" | "recoverFailed" | "tutorialFailed";
      readonly cause: string;
    };

/** What the flow tells the app. */
export interface FlowEvents {
  /** Says an outcome, once. */
  report(outcome: Outcome): void;
  /** The session is now another project: every view reads it again. */
  replaced(project: ProjectSummary): void;
  /** The project was saved as another file, so what is read from its folder may differ. */
  moved(): void;
  /**
   * The session is about to be replaced or closed (`true`), or that is over, done or not
   * (`false`). In between, the app core's session may already be the next one.
   */
  leaving(on: boolean): void;
}

export interface FlowSnapshot {
  /** The project as the app core last described it; `null` before it has. */
  readonly project: ProjectSummary | null;
  readonly prompt: Prompt | null;
  /** The IDs of the datasets that the project's file holds, copied or linked. */
  readonly saved: ReadonlySet<string>;
}

const NONE: ReadonlySet<string> = new Set();
const idsOf = (project: ProjectSummary): ReadonlySet<string> =>
  new Set(project.datasets.map(({ id }) => id));

function codeOf(error: unknown): string | null {
  if (typeof error !== "object" || error === null) return null;
  const code: unknown = Reflect.get(error, "code");
  return typeof code === "string" ? code : null;
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * New, Open, Save, Save as and closing the window (B05-T09), so that nothing is lost
 * silently: whatever would replace or end the session asks about unsaved changes first,
 * and goes on only when they are saved or the user gave them up. A cancelled question, a
 * cancelled Save as and a failed save all leave the session as it was.
 *
 * One request runs at a time. A second one while a question is open does nothing, so two
 * dialogs never compete for the focus.
 */
export class ProjectFlow {
  private state: FlowSnapshot = { project: null, prompt: null, saved: NONE };
  private readonly listeners = new Set<() => void>();
  private answer: ((value: unknown) => void) | null = null;
  private busy = false;
  private asked = 0;
  private failures = 0;
  private readonly port: ProjectPort;
  private events: FlowEvents;
  private hasDraft: () => boolean;

  /** `hasDraft` says whether the Spec tab has edits the app core has never seen. */
  constructor(port: ProjectPort, events: FlowEvents, hasDraft: () => boolean) {
    this.port = port;
    this.events = events;
    this.hasDraft = hasDraft;
  }

  /** Replaces the constructor's `events` and `hasDraft`, as when a view renders again. */
  listen(events: FlowEvents, hasDraft: () => boolean): void {
    this.events = events;
    this.hasDraft = hasDraft;
  }

  /** For `useSyncExternalStore`. */
  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /** For `useSyncExternalStore`: stable between changes. */
  snapshot = (): FlowSnapshot => this.state;

  /** Takes the project as the app core describes it now. */
  accept(project: ProjectSummary): void {
    this.update({ project });
  }

  /** An empty project, once the unsaved changes are settled. */
  create(): Promise<boolean> {
    return this.replace("created", () => this.port.create());
  }

  /**
   * The project at `path`, once the unsaved changes are settled. A failure goes to
   * `failed`, for a dialog that shows it itself; without it, it is reported.
   */
  open(path: string, failed?: (cause: string) => void): Promise<boolean> {
    return this.replace("opened", () => this.port.open(path), failed);
  }

  /** A recent project by its position, once the unsaved changes are settled. */
  openRecent(index: number): Promise<boolean> {
    return this.replace("opened", () => this.port.openRecent(index));
  }

  /** The tutorial's project, once the unsaved changes are settled. */
  tutorial(data: TutorialData): Promise<boolean> {
    return this.replace("tutorial", () => this.port.tutorial(data));
  }

  /** Work an earlier session left, once the unsaved changes are settled. */
  recover(id: number): Promise<boolean> {
    return this.replace("recovered", () => this.port.recover(id));
  }

  /**
   * Whether the window may close, after asking about unsaved changes. `acknowledge` runs
   * as soon as the request is in the user's hands. While a file is being written or read
   * it waits: if that never ends, the host has no acknowledgement and lets the next
   * request close the window, with the work kept (ADR-0017).
   */
  async mayClose(acknowledge: () => void = () => undefined): Promise<boolean> {
    const { asked } = this;
    while (this.busy && this.state.prompt === null) await this.nextChange();
    acknowledge();
    if (this.busy) {
      this.events.report({ kind: "answerFirst" });
      return false;
    }
    // A question was asked and answered meanwhile: the user has moved on.
    if (this.asked !== asked) return false;
    return this.once(() => this.settle());
  }

  /** Saves to the project's file, or asks for one when it has none. */
  save(): Promise<boolean> {
    return this.once(() => this.saveNow());
  }

  /** Asks for a file and saves to it. */
  saveAs(): Promise<boolean> {
    return this.once(async () =>
      this.refusedForNoSpec() ? false : this.askWhere(),
    );
  }

  /** The answer to the unsaved-changes question. */
  answerUnsaved(answer: UnsavedAnswer): void {
    if (this.state.prompt?.kind === "unsaved") this.settlePrompt(answer);
  }

  /** The filled-in Save as dialog; `null` cancels it. */
  answerSaveAs(request: SaveRequest | null): void {
    if (this.state.prompt?.kind === "saveAs") this.settlePrompt(request);
  }

  /** Whether the project's new data goes into the file; `null` cancels the save. */
  answerData(embed: boolean | null): void {
    if (this.state.prompt?.kind === "data") this.settlePrompt(embed);
  }

  /** Whether to replace the file that exists. */
  answerReplace(replace: boolean): void {
    if (this.state.prompt?.kind === "replace") this.settlePrompt(replace);
  }

  /** Runs `work` unless another request is still running, which then goes on alone. */
  private async once(work: () => Promise<boolean>): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    try {
      await this.refresh();
      return await work();
    } finally {
      this.busy = false;
      this.update({ prompt: null });
    }
  }

  /**
   * Asks the app core what the project is now, since the last event may still be on its
   * way. Without an answer in time, what is known stands.
   */
  private async refresh(): Promise<void> {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const late = new Promise<null>((resolve) => {
      timer = setTimeout(() => {
        resolve(null);
      }, CURRENT_WITHIN_MS);
    });
    try {
      const project = await Promise.race([this.port.current(), late]);
      if (project !== null) this.update({ project });
    } catch {
      // The command that follows says what is wrong.
    } finally {
      clearTimeout(timer);
    }
  }

  private replace(
    kind: "created" | "opened" | "recovered" | "tutorial",
    run: () => Promise<ProjectSummary>,
    failed?: (cause: string) => void,
  ): Promise<boolean> {
    return this.once(async () => {
      if (!(await this.settle())) return false;
      let project: ProjectSummary;
      try {
        // The app core reads the whole project before it replaces the session, so a
        // project that cannot be opened leaves everything as it was.
        this.events.leaving(true);
        project = await run();
      } catch (error) {
        this.events.leaving(false);
        const cause = messageOf(error);
        if (failed === undefined) {
          this.events.report({
            kind:
              kind === "recovered"
                ? "recoverFailed"
                : kind === "tutorial"
                  ? "tutorialFailed"
                  : "openFailed",
            cause,
          });
        } else {
          failed(cause);
        }
        return false;
      }
      this.update({
        project,
        saved: kind === "opened" ? idsOf(project) : NONE,
      });
      this.events.replaced(project);
      this.events.leaving(false);
      // The tutorial says itself what comes next.
      if (kind !== "tutorial") this.events.report({ kind, project });
      return true;
    });
  }

  /** Whether the session may go: saved, given up, or with nothing to lose. */
  private async settle(): Promise<boolean> {
    const { project } = this.state;
    const draft = this.hasDraft();
    // A project the app core has not described yet may have changes: ask rather than guess.
    const unsaved = project?.unsavedWork ?? true;
    if (!unsaved && !draft) return true;
    const about: Unsaved = !unsaved
      ? "draftOnly"
      : project?.activeSpec === null
        ? "noSpec"
        : "changes";
    const answer = await this.ask<UnsavedAnswer>({
      kind: "unsaved",
      about,
      draft,
    });
    // Answered: the question closes while what follows runs.
    this.update({ prompt: null });
    if (answer === "discard") return true;
    if (answer === "cancel") return false;
    return this.saveNow();
  }

  private async saveNow(): Promise<boolean> {
    if (this.refusedForNoSpec()) return false;
    if ((this.state.project?.fileName ?? null) === null) return this.askWhere();
    const fresh = () => newData(this.state.project, this.state.saved);
    // The app core copies new data into a project that includes its data without asking
    // again (RFC-0002 §15). Whoever gets the file can read it, so it is named first (F-301).
    const copies = () =>
      this.state.project?.embedsData === true && fresh().some((d) => d.canLink);
    let choose = this.state.project?.needsDataChoice === true || copies();
    for (;;) {
      if (choose) {
        const embed = await this.ask<boolean | null>({ kind: "data" });
        this.update({ prompt: null });
        if (embed === null) return false;
        try {
          this.update({ project: await this.port.chooseData(embed) });
        } catch (error) {
          this.events.report({ kind: "saveFailed", cause: messageOf(error) });
          return false;
        }
      }
      const added = choose ? NONE : new Set(fresh().map(({ id }) => id));
      try {
        this.saved(await this.port.save(), added);
        return true;
      } catch (error) {
        // Data came in after the project was last described.
        if (codeOf(error) === DATA_CHOICE && !choose) {
          choose = true;
          continue;
        }
        this.events.report({ kind: "saveFailed", cause: messageOf(error) });
        return false;
      }
    }
  }

  /** Save as, until it saves or is cancelled; a failure keeps what was filled in. */
  private async askWhere(): Promise<boolean> {
    let failure: SaveFailure | null = null;
    for (;;) {
      const request: SaveRequest | null = await this.ask<SaveRequest | null>({
        kind: "saveAs",
        failure,
      });
      if (request === null) return false;
      const { path, name, embed } = request;
      let { overwrite } = request;
      failure = null;
      for (;;) {
        try {
          // Save as has named all of the data.
          this.saved(await this.port.saveAs(path, { embed, overwrite }), NONE);
          this.events.moved();
          return true;
        } catch (error) {
          if (codeOf(error) !== FILE_EXISTS || overwrite) {
            this.failures += 1;
            failure = { text: messageOf(error), key: this.failures };
            break;
          }
          if (!(await this.ask<boolean>({ kind: "replace", name }))) break;
          overwrite = true;
        }
      }
    }
  }

  private refusedForNoSpec(): boolean {
    const { project } = this.state;
    if (project?.activeSpec !== null) return false;
    this.events.report({ kind: "noSpec" });
    return true;
  }

  private saved(project: ProjectSummary, added: ReadonlySet<string>): void {
    this.update({ project, saved: idsOf(project) });
    this.events.report({
      kind: "saved",
      project,
      draft: this.hasDraft(),
      added: project.datasets.filter(({ id }) => added.has(id)),
    });
  }

  private nextChange(): Promise<void> {
    return new Promise((resolve) => {
      const stop = this.subscribe(() => {
        stop();
        resolve();
      });
    });
  }

  private ask<T>(prompt: Prompt): Promise<T> {
    this.asked += 1;
    return new Promise<T>((resolve) => {
      this.answer = (value) => {
        resolve(value as T);
      };
      this.update({ prompt });
    });
  }

  private settlePrompt(value: unknown): void {
    const { answer } = this;
    // Answered once: a second press on a closing dialog does nothing.
    this.answer = null;
    answer?.(value);
  }

  private update(next: Partial<FlowSnapshot>): void {
    const { project } = next;
    if (this.state.project === null && project != null) {
      // The first description: a file with no changes holds all of the data. With changes
      // it is not known which data is new, so all of it is named at the next Save.
      const holds = project.fileName !== null && !project.unsaved;
      this.state = { ...this.state, saved: holds ? idsOf(project) : NONE };
    }
    this.state = { ...this.state, ...next };
    for (const listener of this.listeners) listener();
  }
}
