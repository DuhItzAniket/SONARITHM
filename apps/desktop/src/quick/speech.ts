// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { Client, CompileReport, DatasetSummary } from "@sonarithm/ipc";

import { bandState } from "../function/readout.ts";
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

/** A length in words: "11 seconds", and below a second "0.046 seconds", never "0 seconds". */
export function lengthText(t: Localizer, seconds: number): string {
  return t.format("unit-second", {
    style: "verbose",
    value: { number: seconds, maximumFractionDigits: seconds < 1 ? 3 : 1 },
  });
}

/**
 * What to do from "Choose what to hear" about a sound that would last too long: the dialog has
 * no pace to change, but the data can often be heard as an audification (F-324).
 */
export async function tooLongText(
  t: Localizer,
  client: Client | null,
  dataset: string,
): Promise<string> {
  try {
    const readout = await client?.call({
      command: "audify_calculate",
      args: { dataset, time: null, k: null, topHz: null },
    });
    if (readout !== undefined && bandState(readout.codes) !== "blocked") {
      return t.format("ui-quick-too-long", {
        audify: "yes",
        field: readout.series,
        duration: lengthText(t, readout.durationS),
      });
    }
  } catch {
    // The rows do not fit an audification either.
  }
  return t.format("ui-quick-too-long", {
    audify: "no",
    field: "",
    duration: "",
  });
}

/** What is said once the sound is made. */
export function readyText(
  t: Localizer,
  field: string,
  { score, counts }: CompileReport,
): string {
  return t.format("ui-quick-ready", {
    field,
    duration: lengthText(t, score?.durationS ?? 0),
    warnings: { number: counts.warnings },
  });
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
