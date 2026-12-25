// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { ProjectSummary } from "@sonarithm/ipc";

import type { SaveTarget } from "./model.ts";

/** The app core's code for a file that exists and may not be replaced unasked. */
const FILE_EXISTS = "SNR-APP-023";

/** What the flow needs from the app core; the adapter turns each into a command. */
export interface ProjectPort {
  create(): Promise<ProjectSummary>;
  open(path: string): Promise<ProjectSummary>;
  openRecent(index: number): Promise<ProjectSummary>;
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
  | {
      readonly kind: "saved";
      readonly project: ProjectSummary;
      readonly draft: boolean;
    }
  | { readonly kind: "noSpec" }
  | {
      readonly kind: "saveFailed" | "openFailed";
      readonly cause: string;
    };

/** What the flow tells the app. */
export interface FlowEvents {
  /** Says an outcome, once. */
  report(outcome: Outcome): void;
  /** The session is now another project: every view reads it again. */
  replaced(project: ProjectSummary): void;
}

export interface FlowSnapshot {
  /** The project as the app core last described it; `null` before it has. */
  readonly project: ProjectSummary | null;
  readonly prompt: Prompt | null;
}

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
  private state: FlowSnapshot = { project: null, prompt: null };
  private readonly listeners = new Set<() => void>();
  private answer: ((value: unknown) => void) | null = null;
  private busy = false;
  private failures = 0;
  private readonly port: ProjectPort;
  private readonly events: FlowEvents;
  private readonly hasDraft: () => boolean;

  /** `hasDraft` says whether the Spec tab has edits the app core has never seen. */
  constructor(port: ProjectPort, events: FlowEvents, hasDraft: () => boolean) {
    this.port = port;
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

  /** The project at `path`, once the unsaved changes are settled. */
  open(path: string): Promise<boolean> {
    return this.replace("opened", () => this.port.open(path));
  }

  /** A recent project by its position, once the unsaved changes are settled. */
  openRecent(index: number): Promise<boolean> {
    return this.replace("opened", () => this.port.openRecent(index));
  }

  /** Whether the window may close, after asking about unsaved changes. */
  mayClose(): Promise<boolean> {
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

  /** Whether to replace the file that exists. */
  answerReplace(replace: boolean): void {
    if (this.state.prompt?.kind === "replace") this.settlePrompt(replace);
  }

  /** Runs `work` unless another request is still running, which then goes on alone. */
  private async once(work: () => Promise<boolean>): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    try {
      return await work();
    } finally {
      this.busy = false;
      this.update({ prompt: null });
    }
  }

  private replace(
    kind: "created" | "opened",
    run: () => Promise<ProjectSummary>,
  ): Promise<boolean> {
    return this.once(async () => {
      if (!(await this.settle())) return false;
      let project: ProjectSummary;
      try {
        // The app core reads the whole project before it replaces the session, so a
        // project that cannot be opened leaves everything as it was.
        project = await run();
      } catch (error) {
        this.events.report({ kind: "openFailed", cause: messageOf(error) });
        return false;
      }
      this.update({ project });
      this.events.replaced(project);
      this.events.report({ kind, project });
      return true;
    });
  }

  /** Whether the session may go: saved, given up, or with nothing to lose. */
  private async settle(): Promise<boolean> {
    const { project } = this.state;
    const draft = this.hasDraft();
    // A project the app core has not described yet may have changes: ask rather than guess.
    const unsaved = project?.unsaved ?? true;
    if (!unsaved && !draft) return true;
    const about: Unsaved = !unsaved
      ? "draftOnly"
      : project !== null && project.activeSpec === null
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
    try {
      this.saved(await this.port.save());
      return true;
    } catch (error) {
      this.events.report({ kind: "saveFailed", cause: messageOf(error) });
      return false;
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
          this.saved(await this.port.saveAs(path, { embed, overwrite }));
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

  private saved(project: ProjectSummary): void {
    this.update({ project });
    this.events.report({ kind: "saved", project, draft: this.hasDraft() });
  }

  private ask<T>(prompt: Prompt): Promise<T> {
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
    this.state = { ...this.state, ...next };
    for (const listener of this.listeners) listener();
  }
}
