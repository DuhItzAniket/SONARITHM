// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Client,
  CompileReport,
  Counts,
  DiagnosticInfo,
  HistoryState,
  IpcError,
  LiveSound,
  PatchOp,
  ReplyFor,
  SpecEffective,
  SpecPatchResult,
  SpecState,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";

/** Diagnostics and the text they were found in, so they can be placed in that text. */
export interface Checked {
  readonly text: string;
  readonly diagnostics: readonly DiagnosticInfo[];
  readonly counts: Counts;
}

/** What the UI shows of the session's spec. Rust owns the spec; this is its projection. */
export interface SpecSnapshot {
  /** The session's spec text, `null` before one is set. */
  readonly text: string | null;
  /** Counts every change of the session's spec, whatever made it (editor, inspector, undo). */
  readonly revision: number;
  /** Counts the changes made with {@link SpecStore.patch}: the Inspector's and the mode's. */
  readonly patches: number;
  /**
   * The text the spec editor's own Apply set last, a new object each time: the editor's
   * new base, never a change made outside it. `null` before its first Apply.
   */
  readonly applied: { readonly text: string } | null;
  /**
   * Counts the projects the session has held: at a new one the editor drops its draft and
   * shows the new project's spec, since the user has already answered for the draft.
   */
  readonly session: number;
  /** Counts the Scores made: a new one plays the data at other times (B04-T04). */
  readonly scores: number;
  /** Counts the compiles that have ended, whether they made a Score or not (C05-T11). */
  readonly compiles: number;
  /** The text the last of them compiled; `null` before the first. */
  readonly compiledText: string | null;
  /** The latest diagnostics: live validation, an apply or a compile. */
  readonly checked: Checked | null;
  /** Whether a newer text is being validated. */
  readonly checking: boolean;
  /**
   * The spec as the compiler reads it, defaults included (`spec_effective`, B05-T02), for
   * the session's current text; `null` until it arrives.
   */
  readonly effective: SpecEffective | null;
  /**
   * The text whose check could not run (the transport failed), so views say so instead of
   * "Checking"; the next change checks again.
   */
  readonly failed: string | null;
}

/**
 * Whether the editor's `draft` needs checking now (B05-T03): it has text, nothing is being
 * checked, the latest check is of another text (typing during an Apply, an inspector patch,
 * a compile), and its own check has not just failed.
 */
export function needsCheck(snapshot: SpecSnapshot, draft: string): boolean {
  return (
    draft.trim() !== "" &&
    !snapshot.checking &&
    snapshot.checked?.text !== draft &&
    snapshot.failed !== draft
  );
}

/** What Apply did (B05-T03). */
export type ApplyOutcome =
  | { readonly kind: "applied"; readonly report: CompileReport }
  /** The spec was set (and is undoable), but the compile could not run. */
  | { readonly kind: "appliedNotCompiled"; readonly error: IpcError }
  | { readonly kind: "notApplied"; readonly error: IpcError };

/** What "Choose what to hear" did. */
export type QuickOutcome =
  | { readonly kind: "made"; readonly report: CompileReport }
  | {
      readonly kind: "failed";
      /** Why, in the app core's words. */
      readonly cause: string;
      /** The code of that reason, when it has one. */
      readonly code: string | null;
      /** Whether the session has the spec it had before. */
      readonly restored: boolean;
    };

/** What compiling the applied spec again did (F-246). */
export type Recompiled =
  | {
      readonly kind: "compiled";
      readonly report: CompileReport;
      /** The last compile before it that made a Score; `null` when there was none. */
      readonly before: CompileReport | null;
    }
  | { readonly kind: "failed"; readonly error: IpcError };

/** What an undo or redo did, and which history it stepped. */
export type HistoryOutcome =
  | {
      readonly kind: "stepped";
      readonly label: string;
      /**
       * Whether the step undid or redid a chart-point correction (C02-T11), which shares
       * the one app history, rather than a spec edit: Undo says which (#528 review).
       */
      readonly correction: boolean;
    }
  | { readonly kind: "nothing" }
  | { readonly kind: "failed"; readonly error: IpcError };

const EMPTY: SpecSnapshot = {
  text: null,
  revision: 0,
  patches: 0,
  applied: null,
  session: 0,
  scores: 0,
  compiles: 0,
  compiledText: null,
  checked: null,
  checking: false,
  effective: null,
  failed: null,
};

function ipcError(error: unknown): IpcError {
  if (error instanceof IpcFailure) {
    const { code, message, hint, pointer } = error;
    return { code, message, hint, pointer };
  }
  return {
    code: "SNR-APP-009",
    message: error instanceof Error ? error.message : String(error),
    hint: null,
    pointer: null,
  };
}

/**
 * The one spec store of the UI (B05-T03): every view that shows or edits the spec (the
 * editor, the inspector of B05-T02, undo and redo) reads it and changes the spec only
 * through it, because the app core sends no event when the spec changes. Each reply that
 * carries the spec (`spec`, `spec_patch`, `history`) updates it, so all views follow the
 * same text. Rust stays authoritative (09 §3).
 */
export class SpecStore {
  private state: SpecSnapshot = EMPTY;
  private readonly listeners = new Set<() => void>();
  private validation = 0;
  private effectiveTicket = 0;
  private compileTicket = 0;
  /** The report of the last compile that made a Score. */
  private made: CompileReport | null = null;
  private readonly client: Client;

  constructor(client: Client) {
    this.client = client;
  }

  /** For `useSyncExternalStore`. */
  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /** For `useSyncExternalStore`: stable between changes. */
  snapshot = (): SpecSnapshot => this.state;

  /** Reads the session's spec (`spec_get`), as at the start. */
  async refresh(): Promise<void> {
    const reply = await this.client.call({ command: "spec_get" });
    this.setText(reply.text);
  }

  /**
   * Reads the spec of a project that has just replaced the session, and compiles it so
   * that it can be played; `null` for a project without a spec.
   */
  async reload(): Promise<CompileReport | null> {
    const { text } = await this.client.call({ command: "spec_get" });
    this.validation += 1;
    this.made = null;
    // A compile still running is the last project's: its report is not this one's.
    this.compileTicket += 1;
    this.setText(text, {
      session: this.state.session + 1,
      applied: null,
      checked: null,
      checking: false,
    });
    return text === null ? null : this.compile(text);
  }

  /** Compiles the session's spec again, as when its data has become available. */
  async recompile(): Promise<CompileReport | null> {
    const { text } = this.state;
    return text === null ? null : this.compile(text);
  }

  /**
   * {@link recompile}, with what a caller needs to say about it: the compile before it, or
   * why it could not run. `null` without a spec.
   */
  async compileAgain(): Promise<Recompiled | null> {
    const before = this.made;
    try {
      const report = await this.recompile();
      return report === null ? null : { kind: "compiled", report, before };
    } catch (error) {
      return { kind: "failed", error: ipcError(error) };
    }
  }

  /**
   * Flips `field` in the listener's profile (`profile_flip_polarity`, SDR-15), which
   * compiles the session's spec again. `null` without a spec; rejects when it was refused.
   */
  async flipPolarity(field: string): Promise<CompileReport | null> {
    const { text } = this.state;
    return text === null
      ? null
      : this.compile(text, {
          command: "profile_flip_polarity",
          args: { field },
        });
  }

  /**
   * Compiles the session's spec, which is `text`; its diagnostics are the latest, unless a
   * newer compile has started or the spec has changed since.
   */
  private async compile(
    text: string,
    request:
      | { readonly command: "compile" }
      | {
          readonly command: "profile_flip_polarity";
          readonly args: { field: string };
        } = { command: "compile" },
  ): Promise<CompileReport> {
    const ticket = ++this.compileTicket;
    const { revision } = this.state;
    const report = await this.client.call(request);
    if (report.ok) this.update({ scores: this.state.scores + 1 });
    if (ticket !== this.compileTicket) return report;
    this.update({ compiles: this.state.compiles + 1, compiledText: text });
    if (report.ok) this.made = report;
    if (revision !== this.state.revision) return report;
    this.validation += 1;
    this.update({
      checked: { text, diagnostics: report.diagnostics, counts: report.counts },
      checking: false,
    });
    return report;
  }

  /**
   * Sets the spec to `text` (`spec_set`, one undoable edit), then compiles it. A text that
   * is not a spec is refused and nothing changes; a spec that does not compile is kept, and
   * the compile's diagnostics are the latest. To the spec editor this is a change made
   * outside it; its own Apply is {@link applyDraft}.
   */
  apply(text: string): Promise<ApplyOutcome> {
    return this.setAndCompile(text, null);
  }

  /**
   * The spec editor's Apply: as {@link apply}, but the text is the editor's own, so it
   * becomes the base its later edits are compared with, whatever was typed before the app
   * core answered. `onSet` runs as soon as the spec is set, before the compile, so the
   * editor's own undo history starts again from the applied text and keeps what is typed
   * while the compile runs.
   */
  applyDraft(text: string, onSet: () => void): Promise<ApplyOutcome> {
    return this.setAndCompile(text, onSet);
  }

  /**
   * The app core's spec for one value of an open dataset along another field (`spec_quick`,
   * one undoable edit), then compiled. When no sound can be made of it, the edit is undone:
   * a person who chose fields and got no sound still has the spec they had.
   */
  async quick(choice: {
    readonly dataset: string;
    readonly x: string;
    readonly y: string;
  }): Promise<QuickOutcome> {
    return this.tryOut(
      this.client.call({ command: "spec_quick", args: { ...choice } }),
    );
  }

  /**
   * Sets the spec to `text` (`spec_set`, one undoable edit) and compiles it, as {@link quick}
   * does: when no sound can be made of it, the edit is undone.
   */
  make(text: string): Promise<QuickOutcome> {
    return this.tryOut(
      this.client.call({ command: "spec_set", args: { text } }),
    );
  }

  /** Compiles the spec that `edit` sets, and takes the edit back when there is no sound. */
  private async tryOut(edit: Promise<SpecState>): Promise<QuickOutcome> {
    let reply: SpecState;
    try {
      reply = await edit;
    } catch (error) {
      const { message, code } = ipcError(error);
      return { kind: "failed", cause: message, code, restored: true };
    }
    this.setText(reply.text);
    const outcome = await this.compileSet(reply.text ?? "");
    if (outcome.kind === "applied" && outcome.report.ok) {
      return { kind: "made", report: outcome.report };
    }
    const reason =
      outcome.kind === "applied"
        ? outcome.report.diagnostics.find((d) => d.severity === "error")
        : outcome.error;
    // The same spec as before was no edit, so there is none to undo.
    const restored =
      reply.undoToken === null || (await this.undo()).kind === "stepped";
    return {
      kind: "failed",
      cause: reason?.message ?? "",
      code: reason?.code ?? null,
      restored,
    };
  }

  /**
   * The app core's spec for a live stream (`spec_live`, one undoable edit), with `sound`, or
   * `null` to keep the sound of the spec there is. It is not compiled: listening does that,
   * window by window. Resolves with the refusal, if any, and with whether there is an edit
   * to undo: the very spec the session had is none.
   */
  async live(choice: {
    readonly stream: string;
    readonly sound: LiveSound | null;
  }): Promise<{
    readonly refused: IpcError | null;
    readonly undoable: boolean;
  }> {
    try {
      const { text, undoToken } = await this.client.call({
        command: "spec_live",
        args: { ...choice },
      });
      this.setText(text);
      return { refused: null, undoable: undoToken !== null };
    } catch (error) {
      return { refused: ipcError(error), undoable: false };
    }
  }

  private async setAndCompile(
    text: string,
    /** The spec editor's, for its own Apply; `null` for a change made elsewhere. */
    onSet: (() => void) | null,
  ): Promise<ApplyOutcome> {
    try {
      const reply = await this.client.call({
        command: "spec_set",
        args: { text },
      });
      // One update, so no view sees the new text without knowing whose it is.
      this.setText(reply.text, onSet === null ? {} : { applied: { text } });
      onSet?.();
    } catch (error) {
      return { kind: "notApplied", error: ipcError(error) };
    }
    return this.compileSet(text);
  }

  /** Compiles the spec just set, which is `text`. */
  private async compileSet(text: string): Promise<ApplyOutcome> {
    try {
      return { kind: "applied", report: await this.compile(text) };
    } catch (error) {
      return { kind: "appliedNotCompiled", error: ipcError(error) };
    }
  }

  /**
   * Clears the latest check when there is nothing to check (an empty editor), so no view
   * shows diagnostics of a text that is gone.
   */
  clearChecked(text: string): void {
    this.validation += 1;
    this.update({
      checked: {
        text,
        diagnostics: [],
        counts: { errors: 0, warnings: 0, info: 0 },
      },
      checking: false,
    });
  }

  /**
   * A JSON Patch (`spec_apply`), as the inspector sends: one undoable edit. With the
   * `generation` it was worked out for, the app core refuses it once the spec has changed or
   * was compiled again.
   */
  async patch(
    patch: readonly PatchOp[],
    label: string | null,
    generation?: number,
  ): Promise<SpecPatchResult> {
    const reply = await this.client.call({
      command: "spec_apply",
      args: {
        patch: [...patch],
        label,
        ...(generation === undefined ? {} : { generation }),
      },
    });
    this.validation += 1;
    this.setText(reply.text, {
      patches: this.state.patches + 1,
      checked: {
        text: reply.text,
        diagnostics: reply.diagnostics,
        counts: reply.counts,
      },
      checking: false,
    });
    return reply;
  }

  /** Steps the spec history back (`history_undo`). */
  undo(): Promise<HistoryOutcome> {
    return this.step("history_undo");
  }

  /** Steps the spec history forward (`history_redo`). */
  redo(): Promise<HistoryOutcome> {
    return this.step("history_redo");
  }

  /**
   * Live validation of a text being edited (`spec_validate`; the session is unchanged). A
   * reply for an older text never replaces a newer one.
   */
  async validate(text: string): Promise<void> {
    const ticket = ++this.validation;
    this.update({ checking: true, failed: null });
    try {
      const reply = await this.client.call({
        command: "spec_validate",
        args: { text },
      });
      if (ticket === this.validation) {
        this.update({
          checked: {
            text,
            diagnostics: reply.diagnostics,
            counts: reply.counts,
          },
          checking: false,
        });
      }
    } catch {
      if (ticket === this.validation) {
        this.update({ checking: false, failed: text });
      }
    }
  }

  private async step(
    command: "history_undo" | "history_redo",
  ): Promise<HistoryOutcome> {
    let reply: HistoryState;
    try {
      reply = await this.client.call({ command });
    } catch (error) {
      return { kind: "failed", error: ipcError(error) };
    }
    if (reply.token === null) {
      return { kind: "nothing" };
    }
    this.setText(reply.spec.text);
    return {
      kind: "stepped",
      label: reply.label ?? "",
      correction: reply.corrections !== null,
    };
  }

  private setText(
    text: string | null,
    more: Partial<
      Pick<
        SpecSnapshot,
        "applied" | "session" | "checked" | "checking" | "patches"
      >
    > = {},
  ): void {
    // Only a new text is a change: the revision counts changes of the spec, and the editor
    // reads a new revision as a change made outside it (#505 review).
    const changed = text !== this.state.text;
    this.update({
      text,
      revision: changed ? this.state.revision + 1 : this.state.revision,
      ...more,
    });
    // The effective spec follows the text; one still missing (its fetch failed) is asked
    // for again, without counting a change.
    // Another project's data may give the same text other defaults.
    if (
      changed ||
      this.state.effective === null ||
      more.session !== undefined
    ) {
      void this.loadEffective();
    }
  }

  /** What each scale on `tonic` costs in the pitch range of `track` (SDR-10; C04-T09). */
  scales(track: string, tonic: string): Promise<ReplyFor<"music_scales">> {
    return this.client.call({
      command: "music_scales",
      args: { track, tonic },
    });
  }

  /** Plays the instrument of `track`, when somebody asks for it (C04-T09, A11Y-15). */
  hear(track: string): Promise<ReplyFor<"instrument_preview">> {
    return this.client.call({
      command: "instrument_preview",
      args: { track },
    });
  }

  /** Asks for the effective spec of the current text; an older answer never wins. */
  private async loadEffective(): Promise<void> {
    const ticket = ++this.effectiveTicket;
    try {
      const reply = await this.client.call({ command: "spec_effective" });
      if (ticket === this.effectiveTicket) this.update({ effective: reply });
    } catch {
      // A host without the command (an older app core) leaves the inspector empty.
    }
  }

  private update(next: Partial<SpecSnapshot>): void {
    this.state = { ...this.state, ...next };
    for (const listener of this.listeners) listener();
  }
}
