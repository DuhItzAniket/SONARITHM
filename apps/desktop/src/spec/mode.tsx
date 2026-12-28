// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import { IpcFailure } from "@sonarithm/ipc";

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import { useCommand } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { useSpecContext, useSpecSnapshot } from "./context.ts";
import type { SpecModeName } from "./mode-patch.ts";
import { MODES, modePatch } from "./mode-patch.ts";
import type { SpecStore } from "./store.ts";

/**
 * The mode a spec text records: analysis when the key is absent (the compiler's default,
 * SDR-36), `null` when there is no spec or it is not a JSON object.
 */
export function modeOf(text: string | null): SpecModeName | null {
  if (text === null) return null;
  let spec: unknown;
  try {
    spec = JSON.parse(text);
  } catch {
    return null;
  }
  if (typeof spec !== "object" || spec === null || Array.isArray(spec)) {
    return null;
  }
  const mode: unknown = Reflect.get(spec, "mode");
  return MODES.find((m) => m === mode) ?? "analysis";
}

/**
 * Sets the spec's mode, or its default with `null`, as one undoable edit (`spec_apply`),
 * unless it already is that mode. The app core says the change, with E-MODE, and logs it
 * (ADR-0017 "Mode changes"). What is said here: that musical settings went with it, which
 * only Presentation has (F-341), and a refusal.
 */
export function setMode(
  store: SpecStore,
  t: Localizer,
  mode: SpecModeName | null,
  say: (text: string, assertive: boolean) => void,
): void {
  const { text } = store.snapshot();
  if (modeOf(text) === mode) return;
  const { patch, removed } = modePatch(text, mode);
  const name = t.format("ui-section-mode");
  store
    .patch(
      patch,
      t.format(mode === null ? "ui-edit-reset" : "ui-edit-set", { name }),
    )
    .then(
      () => {
        const said = [
          ...(mode === null
            ? [t.format("ui-inspector-reset-done", { name })]
            : []),
          ...(removed === null
            ? []
            : [t.format("ui-mode-music-removed", { what: removed })]),
        ];
        if (said.length > 0) say(said.join(" "), false);
      },
      (error: unknown) => {
        const cause =
          error instanceof IpcFailure ? error.message : String(error);
        say(t.format("ui-inspector-refused", { cause }), true);
      },
    );
}

/**
 * The current mode in the Status region, always shown (sound-design §2). Plain text, not a
 * live region: the app core already says each change.
 */
export function ModeStatus({ className }: { readonly className?: string }) {
  const t = useLocalizer();
  const context = useSpecContext();
  const snapshot = useSpecSnapshot(context?.store ?? null);
  const mode = modeOf(snapshot.text);
  if (mode === null) return null;
  return (
    <p className={className} data-testid="mode-status">
      {t.format("ui-status-mode", { mode })}
    </p>
  );
}

/** The palette's mode commands: `spec.modeAnalysis`, `spec.modePresentation`, `spec.modeMonitoring`. */
export function ModeCommands({
  announcer,
}: {
  readonly announcer: RoutedAnnouncer;
}) {
  const t = useLocalizer();
  const context = useSpecContext();
  const run = (mode: SpecModeName) => {
    const store = context?.store;
    if (store === undefined) return;
    if (store.snapshot().text === null) {
      announcer.announce({
        text: t.format("ui-mode-no-spec"),
        assertive: true,
      });
      return;
    }
    setMode(store, t, mode, (text, assertive) => {
      announcer.announce({ text, assertive });
    });
  };
  useCommand("spec.modeAnalysis", () => {
    run("analysis");
  });
  useCommand("spec.modePresentation", () => {
    run("presentation");
  });
  useCommand("spec.modeMonitoring", () => {
    run("monitoring");
  });
  return null;
}
