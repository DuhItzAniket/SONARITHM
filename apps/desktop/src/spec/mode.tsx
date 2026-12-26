// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { IpcFailure } from "@sonarithm/ipc";

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import { useCommand } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { useSpecContext, useSpecSnapshot } from "./context.ts";
import type { SpecStore } from "./store.ts";

/** The modes, in the order the UI offers them (SDR-36; sound-design §2). */
export const MODES = ["analysis", "presentation", "monitoring"] as const;
export type SpecModeName = (typeof MODES)[number];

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
 * Sets the spec's mode as one undoable edit (`spec_apply`), unless it already is that mode.
 * The app core says the change, with E-MODE, and logs it (ADR-0017 "Mode changes"), so the
 * UI adds no speech of its own; a refusal is said here.
 */
export function setMode(
  store: SpecStore,
  mode: SpecModeName,
  label: string,
  refused: (cause: string) => void,
): void {
  if (modeOf(store.snapshot().text) === mode) return;
  store
    .patch([{ op: "add", path: "/mode", value: mode }], label)
    .catch((error: unknown) => {
      refused(error instanceof IpcFailure ? error.message : String(error));
    });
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
    setMode(
      store,
      mode,
      t.format("ui-edit-set", { name: t.format("ui-section-mode") }),
      (cause) => {
        announcer.announce({
          text: t.format("ui-inspector-refused", { cause }),
          assertive: true,
        });
      },
    );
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
