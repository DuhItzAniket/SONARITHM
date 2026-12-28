// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { ExportResult } from "@sonarithm/ipc";

/** "1 minute 31 seconds": a length in words, rounded to the second. */
export function durationText(t: Localizer, seconds: number): string {
  const whole = Math.max(0, Math.round(seconds));
  return t.format("ui-export-duration", {
    minutes: { number: Math.floor(whole / 60) },
    seconds: { number: whole % 60 },
  });
}

/**
 * What is said when an export is done: its result, and then what the render warned about.
 * One warning is said in full; of more, the first and how many others the dialog lists.
 */
export function doneSpeech(t: Localizer, result: ExportResult): string {
  const said = [resultSpeech(t, result)];
  const [first, ...others] = result.diagnostics;
  if (first !== undefined) {
    said.push(t.format("ui-export-warning", { message: first.message }));
  }
  if (others.length > 0) {
    said.push(
      t.format("ui-export-more-warnings", { count: { number: others.length } }),
    );
  }
  return said.join(" ");
}

/**
 * What an export says when it is done (B05-T05; A11Y-24, T-11): the file, its length, sample
 * rate and loudness, and where the cues went. Said once, and shown as the dialog's result.
 * The rate is in words ("48 kilohertz"), so speech and the text agree.
 */
export function resultSpeech(t: Localizer, result: ExportResult): string {
  const rate = t.format("unit-kilohertz", {
    style: "verbose",
    value: { number: result.sampleRate / 1000, maximumFractionDigits: 1 },
  });
  const loudness =
    result.integratedLufs === null
      ? t.format("ui-export-silent")
      : t.format("unit-other", {
          value: {
            number: result.integratedLufs,
            minimumFractionDigits: 1,
            maximumFractionDigits: 1,
          },
          unit: "LUFS",
        });
  const done = t.format("ui-export-done", {
    name: result.audio,
    duration: durationText(t, result.durationS),
    rate,
    loudness,
  });
  return result.cues === null
    ? done
    : `${done} ${t.format("ui-export-done-cues", { cues: result.cues })}`;
}
