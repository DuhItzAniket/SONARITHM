// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { InstrumentInfo } from "@sonarithm/ipc";
import type { CodeEditorHandle } from "@sonarithm/ui/code-editor";
import { createContext, use, useSyncExternalStore } from "react";

import type { DiagnosticStep, PlacedDiagnostic } from "./speech.ts";
import type { SpecSnapshot, SpecStore } from "./store.ts";

/**
 * The editor as the app's commands see it. The editor loads on demand (PB-07), so a
 * command run before it is shown waits here until it mounts.
 */
export class EditorBridge {
  private handle: CodeEditorHandle | null = null;
  private pending: {
    readonly action: (handle: CodeEditorHandle) => void;
    readonly unavailable: (() => void) | undefined;
  }[] = [];
  private placed: readonly PlacedDiagnostic[] = [];
  private text: string | null = null;
  private readonly listeners = new Set<() => void>();
  /** Where F8 last went, so diagnostics at one offset are each reached (B05-T03). */
  lastStep: DiagnosticStep | null = null;

  /** For `useSyncExternalStore`: the editor's draft. */
  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /**
   * The text in the editor, applied or not; `null` while the editor has not loaded. The
   * Diagnostics tab shows only diagnostics found in this text.
   */
  draft = (): string | null => this.text;

  /** Whether the editor holds edits that are not applied to the session's `text`. */
  hasUnapplied(text: string | null): boolean {
    return this.text !== null && this.text !== (text ?? "");
  }

  /** Called by the editor on every edit. */
  setDraft(text: string | null): void {
    if (text === this.text) return;
    this.text = text;
    for (const listener of this.listeners) listener();
  }

  /** The diagnostics placed in the editor's current text, in text order. */
  get diagnostics(): readonly PlacedDiagnostic[] {
    return this.placed;
  }

  /** Called by the editor whenever its diagnostics change. */
  setDiagnostics(diagnostics: readonly PlacedDiagnostic[]): void {
    this.placed = [...diagnostics].sort(
      (a, b) => (a.span?.from ?? 0) - (b.span?.from ?? 0),
    );
    this.lastStep = null;
  }

  /**
   * Called by the editor when it mounts. What waited for it runs a moment later, and in the
   * editor there is then: in development StrictMode mounts each view twice in one go, and the
   * first editor took the focus and the selection with it.
   */
  attach(handle: CodeEditorHandle): void {
    this.handle = handle;
    if (this.pending.length === 0) return;
    queueMicrotask(() => {
      if (this.handle === null) return;
      const waiting = this.pending;
      this.pending = [];
      for (const { action } of waiting) action(this.handle);
    });
  }

  /** Called by the editor when it unmounts. */
  detach(handle: CodeEditorHandle): void {
    if (this.handle === handle) {
      this.handle = null;
      this.placed = [];
      this.lastStep = null;
      this.setDraft(null);
    }
  }

  private failed = false;

  /**
   * Called when the editor's code could not load: nothing queued will ever run, so each
   * queued command says why instead.
   */
  markUnavailable(): void {
    this.failed = true;
    const waiting = this.pending;
    this.pending = [];
    for (const { unavailable } of waiting) unavailable?.();
  }

  /**
   * Runs `action` with the editor now, or once it mounts. If the editor could not load,
   * `unavailable` runs instead, so a command says why it did nothing.
   */
  withEditor(
    action: (handle: CodeEditorHandle) => void,
    unavailable?: () => void,
  ): void {
    if (this.handle !== null) action(this.handle);
    else if (this.failed) unavailable?.();
    else this.pending.push({ action, unavailable });
  }
}

/** The spec store and the editor bridge, for the views below the app root. */
export interface SpecContextValue {
  readonly store: SpecStore;
  readonly bridge: EditorBridge;
}

export const SpecContext = createContext<SpecContextValue | null>(null);

/** The spec context, or `null` before the app core answers. */
export function useSpecContext(): SpecContextValue | null {
  return use(SpecContext);
}

const NO_SPEC: SpecSnapshot = {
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
const noop = () => () => undefined;

/** Only the session's spec text, for a view that need not follow checks and compiles. */
export function useSpecText(store: SpecStore | null): string | null {
  return useSyncExternalStore(
    store?.subscribe ?? noop,
    () => store?.snapshot().text ?? null,
  );
}

/** The instruments that `spec_effective` lists; none before the app core has answered. */
export function useInstruments(
  store: SpecStore | null,
): readonly InstrumentInfo[] {
  return useSyncExternalStore(
    store?.subscribe ?? noop,
    () => store?.snapshot().effective?.instruments ?? NO_INSTRUMENTS,
  );
}
const NO_INSTRUMENTS: readonly InstrumentInfo[] = [];

/** How many Scores the session has made ({@link SpecSnapshot.scores}). */
export function useScores(store: SpecStore | null): number {
  return useSyncExternalStore(
    store?.subscribe ?? noop,
    () => store?.snapshot().scores ?? 0,
  );
}

/** Only how often the spec was changed with a patch, by the Inspector or the mode. */
export function useSpecPatches(store: SpecStore | null): number {
  return useSyncExternalStore(
    store?.subscribe ?? noop,
    () => store?.snapshot().patches ?? 0,
  );
}

/** The session's spec as the store last saw it, re-rendering on every change. */
export function useSpecSnapshot(store: SpecStore | null): SpecSnapshot {
  return useSyncExternalStore(
    store?.subscribe ?? noop,
    store?.snapshot ?? (() => NO_SPEC),
  );
}
