// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";

import type { Join } from "./announcer.ts";

/** Whether a text ends its sentence itself, also inside closing quotes or brackets. */
const ENDS_SENTENCE = /\p{Sentence_Terminal}[\p{Pe}\p{Pf}"']*$/u;

/**
 * Joins two announcements spoken together through the catalogue, as separate sentences:
 * a value such as "28.7 °C" gets the stop it lacks.
 */
export function joinAnnouncements(t: Localizer): Join {
  return (first, rest) =>
    t.format(
      ENDS_SENTENCE.test(first) ? "ui-announcements-join" : "announce-join",
      { first, rest },
    );
}
