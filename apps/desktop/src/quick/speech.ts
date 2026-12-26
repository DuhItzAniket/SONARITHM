// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { DatasetSummary } from "@sonarithm/ipc";

import type { Announcement } from "../announcer/announcer.ts";
import { applySpeech } from "../spec/speech.ts";
import type { ApplyOutcome } from "../spec/store.ts";
import type { Nothing, Refusal } from "./model.ts";
import { choicesOf } from "./model.ts";

/** Why nothing in the data called `name` can be heard from "Choose what to hear". */
export function refusalText(
  t: Localizer,
  name: string,
  refusal: Refusal,
): string {
  return refusal.reason === "one-field"
    ? t.format("ui-quick-one-field", { name, field: refusal.field })
    : t.format("ui-quick-no-numbers", { name });
}

/** What comes after opening `dataset`: how to hear it, or why it cannot be heard. */
export function nextStep(t: Localizer, dataset: DatasetSummary): string {
  const found = choicesOf(dataset);
  return "refusal" in found
    ? refusalText(t, dataset.name, found.refusal)
    : t.format("ui-open-next-step");
}

/** What is said once the spec is made: ready to play, else what Apply says of a failure. */
export function quickSpeech(
  t: Localizer,
  field: string,
  outcome: ApplyOutcome,
): Announcement {
  if (
    outcome.kind !== "applied" ||
    !outcome.report.ok ||
    outcome.report.score === null
  ) {
    return { text: applySpeech(t, outcome), assertive: false, error: true };
  }
  const { score, counts } = outcome.report;
  return {
    text: t.format("ui-quick-ready", {
      field,
      duration: t.format("unit-second", {
        style: "verbose",
        value: { number: score.durationS, maximumFractionDigits: 1 },
      }),
      warnings: { number: counts.warnings },
    }),
    assertive: false,
  };
}

/** Why Play does nothing yet, and what to do about it. */
export function playReason(t: Localizer, nothing: Nothing): string {
  return t.format("ui-transport-nothing", { reason: nothing });
}

/** Why the explorer's keys do nothing yet, or explore other data. */
export function exploreReason(
  t: Localizer,
  nothing: Nothing,
  name: string,
): string {
  return t.format("ui-explorer-nothing", { reason: nothing, name });
}
