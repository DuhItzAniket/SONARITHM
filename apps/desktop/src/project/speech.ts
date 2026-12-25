// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";

import type { Announcement } from "../announcer/announcer.ts";
import type { Outcome } from "./flow.ts";
import { projectName, unavailableCount } from "./model.ts";

/** What is said for an outcome of the project flow, once. File names only (rule 9). */
export function outcomeSpeech(t: Localizer, outcome: Outcome): Announcement {
  const status = (text: string): Announcement => ({ text, assertive: false });
  const alert = (text: string): Announcement => ({ text, assertive: true });
  switch (outcome.kind) {
    case "created":
      return status(t.format("ui-project-new-done"));
    case "opened": {
      const name = projectName(t, outcome.project);
      const count = unavailableCount(outcome.project);
      return status(
        count === 0
          ? t.format("ui-project-opened", { name })
          : t.format("ui-project-opened-unavailable", {
              name,
              count: { number: count },
            }),
      );
    }
    case "saved":
      return status(
        t.format(
          outcome.draft ? "ui-project-save-done-draft" : "ui-project-save-done",
          { name: outcome.project.fileName ?? projectName(t, outcome.project) },
        ),
      );
    case "noSpec":
      return alert(t.format("ui-project-no-spec"));
    case "saveFailed":
      return alert(t.format("ui-project-failed", { cause: outcome.cause }));
    case "openFailed":
      return alert(
        t.format("ui-project-open-failed", { cause: outcome.cause }),
      );
  }
}
