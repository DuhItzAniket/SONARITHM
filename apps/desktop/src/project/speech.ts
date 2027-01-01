// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";

import type { Announcement } from "../announcer/announcer.ts";
import { dataLabels, namesOf } from "./data.ts";
import type { Outcome } from "./flow.ts";
import { projectNotes, projectName, unavailable } from "./model.ts";

/** What is said for an outcome of the project flow, once. File names only (rule 9). */
export function outcomeSpeech(
  t: Localizer,
  outcome: Outcome,
  /** For a project just opened or recovered: what else to say of it, such as its stream. */
  more: string | null = null,
): Announcement {
  const status = (text: string): Announcement => ({ text, assertive: false });
  // Done, but something is missing: polite, and heard with speech off all the same.
  const partly = (text: string, missing: boolean): Announcement =>
    missing ? { ...status(text), error: true } : status(text);
  const alert = (text: string): Announcement => ({ text, assertive: true });
  switch (outcome.kind) {
    case "created":
      return status(t.format("ui-project-new-done"));
    case "opened": {
      const name = projectName(t, outcome.project);
      const count = unavailable(outcome.project).length;
      const notes = projectNotes(outcome.project).length;
      const text =
        count === 0
          ? t.format("ui-project-opened", { name })
          : t.format("ui-project-opened-unavailable", {
              name,
              count: { number: count },
            });
      // Each unavailable file has its own note, so only further ones are worth a word.
      return partly(
        [
          text,
          ...(notes > count ? [t.format("ui-project-opened-notes")] : []),
          ...(more === null ? [] : [more]),
        ].join(" "),
        count > 0 ||
          projectNotes(outcome.project).some((d) => d.severity !== "info"),
      );
    }
    case "recovered":
      return status(
        [
          t.format("ui-recovery-recovered"),
          ...(more === null ? [] : [more]),
        ].join(" "),
      );
    case "saved": {
      const text = t.format(
        outcome.draft ? "ui-project-save-done-draft" : "ui-project-save-done",
        { name: outcome.project.fileName ?? projectName(t, outcome.project) },
      );
      // Data that went into the file, or that it links to, without a question (F-301).
      const labels = dataLabels(t, outcome.project.datasets);
      const added = (linked: boolean, id: string) => {
        const names = outcome.added.filter((d) => d.linked === linked);
        return names.length === 0
          ? []
          : [t.format(id, { names: namesOf(t, labels, names) })];
      };
      // A save warns only about data it could not link to; the message names the file.
      return partly(
        [
          text,
          ...added(false, "ui-project-save-included"),
          ...added(true, "ui-project-save-linked"),
          ...outcome.project.diagnostics.map((d) => d.message),
        ].join(" "),
        outcome.project.diagnostics.length > 0,
      );
    }
    case "noSpec":
      return alert(t.format("ui-project-no-spec"));
    case "answerFirst":
      return alert(t.format("ui-project-answer-first"));
    case "recoverFailed":
      return alert(t.format("ui-recovery-failed", { cause: outcome.cause }));
    case "tutorialFailed":
      return alert(t.format("tutorial-failed", { cause: outcome.cause }));
    case "saveFailed":
      return alert(t.format("ui-project-failed", { cause: outcome.cause }));
    case "openFailed":
      return alert(
        t.format("ui-project-open-failed", { cause: outcome.cause }),
      );
  }
}
