// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";

import type { RoutedAnnouncer } from "../announcer/announcer.ts";
import type { SpecContextValue } from "./context.ts";
import type { PlacedDiagnostic } from "./speech.ts";
import { diagnosticSpeech } from "./speech.ts";

/**
 * Shows the spec editor at the place of `target` and says it, as Enter on a row of the
 * Diagnostics tab or of the Checks does (keyboard §5.10).
 */
export function goToDiagnostic(
  t: Localizer,
  context: SpecContextValue,
  announcer: RoutedAnnouncer,
  showSpec: () => void,
  target: PlacedDiagnostic,
): void {
  showSpec();
  context.bridge.withEditor(
    (editor) => {
      editor.select(target.span?.from ?? 0);
      announcer.announce({
        text: diagnosticSpeech(t, target),
        assertive: false,
        error: target.severity === "error",
      });
    },
    () => {
      announcer.announce({
        text: t.format("ui-spec-editor-unavailable"),
        assertive: true,
      });
    },
  );
}
