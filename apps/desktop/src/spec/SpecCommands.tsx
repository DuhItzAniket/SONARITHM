// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import { useCommand } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { streamRead } from "../streams/model.ts";
import { useSpecContext } from "./context.ts";
import type { PlacedDiagnostic } from "./speech.ts";
import {
  applySpeech,
  diagnosticSpeech,
  historySpeech,
  stepDiagnostic,
} from "./speech.ts";

/**
 * The spec editor's commands (B05-T03; keyboard-and-navigation §5.9), registered for the
 * whole app like the explorer's, so the palette lists and runs them from anywhere (KB-01).
 * Their keys work only in the editor (scope `editor`). A command run while the Spec tab is
 * hidden shows it first and waits for the editor to load.
 *
 * Undo and Redo outside the editor step the spec history (`history_undo`, `history_redo`)
 * and say so. Inside it, Primary+Z undoes typing until there is none left to undo; the
 * editor says which happened, so the two histories are never confused.
 */
export function SpecCommands({
  announcer,
  showSpec,
  live,
  onStepped,
}: {
  readonly announcer: RoutedAnnouncer;
  /** Selects the Spec tab, so the editor renders. */
  readonly showSpec: () => void;
  /** Whether a live stream is listened to: its sound does not follow the spec. */
  readonly live: boolean;
  /** Undo or Redo has changed the spec. */
  readonly onStepped: () => void;
}) {
  const t = useLocalizer();
  const context = useSpecContext();
  const say = (text: string, assertive = false) => {
    announcer.announce({ text, assertive });
  };
  /** Says a failure politely; it is spoken with speech off too. */
  const sayError = (text: string) => {
    announcer.announce({ text, assertive: false, error: true });
  };
  /** Says what a key that can be held just did: the next press makes it stale. */
  const sayStep = (text: string) => {
    announcer.announce({ text, assertive: false, passing: true });
  };
  const withEditor: NonNullable<typeof context>["bridge"]["withEditor"] = (
    action,
  ) => {
    if (context === null) return;
    showSpec();
    context.bridge.withEditor(action, () => {
      say(t.format("ui-spec-editor-unavailable"), true);
    });
  };
  const goTo = (direction: "next" | "previous") => {
    withEditor((editor) => {
      const bridge = context?.bridge;
      const placed: readonly PlacedDiagnostic[] = bridge?.diagnostics ?? [];
      const sorted = placed.map((d) => ({ d, from: d.span?.from ?? 0 }));
      const caret = editor.caret();
      const index = stepDiagnostic(
        sorted,
        caret,
        bridge?.lastStep ?? null,
        direction,
      );
      const target = index === null ? undefined : sorted[index];
      if (index === null || target === undefined) {
        editor.focus();
        say(t.format("ui-spec-no-diagnostics"));
        return;
      }
      editor.select(target.from);
      if (bridge !== undefined) bridge.lastStep = { index, caret: target.from };
      announcer.announce({
        text: diagnosticSpeech(t, target.d),
        assertive: false,
        passing: true,
        // Asked for by a key, and an error: said with speech off too (keyboard §5.9).
        error: target.d.severity === "error",
      });
    });
  };

  useCommand("spec.edit", () => {
    withEditor((editor) => {
      editor.focus();
    });
  });
  useCommand("spec.apply", () => {
    withEditor((editor) => {
      const store = context?.store;
      if (store === undefined) return;
      void store
        .applyDraft(editor.text(), () => {
          // The applied text is now a spec change: Undo outside steps it back, and the
          // editor's own undo starts again from here, as soon as the spec is set, so what
          // is typed while the compile runs keeps its own undo.
          editor.resetHistory();
        })
        .then((outcome) => {
          // A stream's spec is only checked here: listening plays it.
          if (
            outcome.kind === "applied" &&
            outcome.report.ok &&
            streamRead(store.snapshot().text) !== null
          ) {
            say(
              t.format("ui-spec-applied-stream", { on: live ? "yes" : "no" }),
            );
            return;
          }
          const text = applySpeech(t, outcome);
          if (outcome.kind !== "applied") say(text, true);
          else if (outcome.report.ok) say(text);
          else sayError(text);
        });
    });
  });
  useCommand("spec.nextDiagnostic", () => {
    goTo("next");
  });
  useCommand("spec.previousDiagnostic", () => {
    goTo("previous");
  });
  useCommand("spec.format", () => {
    withEditor((editor) => {
      // The formatter loads with the editor's parser, not at start-up (PB-07).
      void import("./format.ts").then(({ formatJson }) => {
        const formatted = formatJson(editor.text());
        if (!formatted.ok) {
          editor.select(formatted.offset);
          sayError(t.format("ui-spec-format-failed"));
          return;
        }
        editor.replaceAll(formatted.text);
        editor.focus();
        say(t.format("ui-spec-formatted"));
      });
    });
  });
  useCommand("spec.complete", () => {
    withEditor((editor) => {
      editor.focus();
      if (!editor.complete()) say(t.format("ui-spec-no-completions"));
    });
  });
  useCommand("spec.find", () => {
    withEditor((editor) => {
      editor.openSearch();
    });
  });
  const history = (step: "undo" | "redo") => {
    const store = context?.store;
    if (store === undefined) return;
    const played = streamRead(store.snapshot().text) !== null;
    void (step === "undo" ? store.undo() : store.redo()).then((outcome) => {
      const text = historySpeech(t, step, outcome);
      if (outcome.kind === "failed") {
        sayError(text);
        return;
      }
      // The step took the stream's spec away, but the stream is still heard.
      const goesOn =
        live && played && streamRead(store.snapshot().text) === null;
      sayStep(goesOn ? `${text}. ${t.format("ui-history-live")}` : text);
      if (outcome.kind === "stepped" && !outcome.correction) onStepped();
    });
  };
  useCommand("edit.undo", () => {
    history("undo");
  });
  useCommand("edit.redo", () => {
    history("redo");
  });
  return null;
}
