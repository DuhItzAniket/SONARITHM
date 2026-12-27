// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { CompileReport, DiagnosticInfo } from "@sonarithm/ipc";

import type { ApplyOutcome, HistoryOutcome } from "./store.ts";

/**
 * Diagnostics in words, and the step from one to the next (B05-T03). No parser here: the
 * app's commands use this at start-up, while placing diagnostics in the text (`place.ts`)
 * loads with the editor.
 */

/** A span of the spec text: offsets from and to. */
export interface Span {
  readonly from: number;
  readonly to: number;
}

/** A line and column, both counted from 1. */
export interface LineColumn {
  readonly line: number;
  readonly column: number;
}

/** The severities the app core reports (DiagnosticInfo.severity). */
export type Severity = "error" | "warning" | "info";

/** A diagnostic placed in the text it was found in. */
export interface PlacedDiagnostic {
  /** Its index in the validator's order, as text: stable while the check is current. */
  readonly id: string;
  readonly info: DiagnosticInfo;
  readonly severity: Severity;
  /** Where it is, or `null` for the whole spec. */
  readonly span: Span | null;
  readonly at: LineColumn | null;
}

/** Where F8 last went: the index in the sorted list and the caret it left. */
export interface DiagnosticStep {
  readonly index: number;
  readonly caret: number;
}

/**
 * The index of the next (or previous) diagnostic in `sorted` (by offset), wrapping at the
 * ends; `null` if there is none. While the caret is where the last step left it, steps go by
 * index, so several diagnostics at one offset (one pointer, or the whole spec at 0) are each
 * reached; once the caret has moved, the step starts from the caret.
 */
export function stepDiagnostic(
  sorted: readonly { readonly from: number }[],
  caret: number,
  last: DiagnosticStep | null,
  direction: "next" | "previous",
): number | null {
  const count = sorted.length;
  if (count === 0) return null;
  if (last?.caret === caret && last.index < count) {
    return direction === "next"
      ? (last.index + 1) % count
      : (last.index - 1 + count) % count;
  }
  if (direction === "next") {
    const found = sorted.findIndex((d) => d.from > caret);
    return found === -1 ? 0 : found;
  }
  const found = sorted.findLastIndex((d) => d.from < caret);
  return found === -1 ? count - 1 : found;
}

/** The severity in words. */
export function severityLabel(t: Localizer, severity: Severity): string {
  return t.format(`ui-severity-${severity}`);
}

/** "Line 4, column 12", or "Whole spec". */
export function locationText(t: Localizer, at: LineColumn | null): string {
  return at === null
    ? t.format("ui-diagnostic-location-none")
    : t.format("ui-diagnostic-location", {
        line: { number: at.line },
        column: { number: at.column },
      });
}

/** The code and the app core's message, as one detail. */
export function detailOf(info: DiagnosticInfo): string {
  return `${info.code}: ${info.message}`;
}

/** The app core's code for a compile that takes more than it may. */
export const OVER_BUDGET = "SNR-COMP-021";

/**
 * The app core's message, and for a sound that would last too long what to do about it in the
 * spec, where the pace is. The message itself does not say it, because "Choose what to hear"
 * has no pace to change (F-324). Too many events have the same code, but no place.
 */
export function messageOf(t: Localizer, info: DiagnosticInfo): string {
  return info.code === OVER_BUDGET && info.pointer !== null
    ? `${info.message} ${t.format("ui-spec-too-long")}`
    : info.message;
}

/** What F8 and Enter on a diagnostic say (keyboard §5.9, §5.10). */
export function diagnosticSpeech(
  t: Localizer,
  placed: PlacedDiagnostic,
): string {
  const at = placed.at ?? { line: 1, column: 1 };
  return t.format("ui-spec-diagnostic", {
    severity: severityLabel(t, placed.severity),
    line: { number: at.line },
    column: { number: at.column },
    detail: `${placed.info.code}: ${messageOf(t, placed.info)}`,
  });
}

/** What Apply says: applied and compiled, applied with errors, or not applied. */
export function applySpeech(t: Localizer, outcome: ApplyOutcome): string {
  if (outcome.kind === "notApplied") {
    return t.format("ui-spec-not-applied", { cause: outcome.error.message });
  }
  if (outcome.kind === "appliedNotCompiled") {
    return t.format("ui-spec-applied-compile-failed", {
      cause: outcome.error.message,
    });
  }
  const report: CompileReport = outcome.report;
  if (report.ok && report.score !== null) {
    return t.format("ui-spec-applied", {
      count: { number: report.score.tracks.length },
      duration: t.format("unit-second", {
        style: "verbose",
        value: { number: report.score.durationS, maximumFractionDigits: 1 },
      }),
      warnings: { number: report.counts.warnings },
    });
  }
  const first = report.diagnostics.find((d) => d.severity === "error");
  return t.format("ui-spec-applied-not-compiled", {
    errors: { number: report.counts.errors },
    detail: first === undefined ? "" : `${first.code}: ${messageOf(t, first)}`,
  });
}

/** What Undo and Redo say about the spec history (B05-T03): which history, and the edit. */
export function historySpeech(
  t: Localizer,
  step: "undo" | "redo",
  outcome: HistoryOutcome,
): string {
  if (outcome.kind === "failed") {
    return outcome.error.message;
  }
  if (outcome.kind === "nothing") {
    return t.format(
      step === "undo" ? "ui-nothing-to-undo" : "ui-nothing-to-redo",
    );
  }
  // The one history holds spec edits and chart-point corrections: say which was stepped.
  const message = outcome.correction
    ? step === "undo"
      ? "ui-undo-correction"
      : "ui-redo-correction"
    : step === "undo"
      ? "ui-undo-spec"
      : "ui-redo-spec";
  return t.format(message, { label: outcome.label });
}
