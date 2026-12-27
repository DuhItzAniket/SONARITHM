// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/** The level meter's words: what it shows, what a screen reader reads, and the answer. */
import type { Localizer } from "@sonarithm/i18n";

import type { LevelAnswer, LimitMark, Reading } from "./level.ts";
import { LEVEL_FLOOR_DB } from "./level.ts";

/**
 * A volume at or below this explains why little or nothing is heard, so the answer says it
 * (INFER): 20 dB down, as far as speech ducks the sound.
 */
const LOW_VOLUME_DB = -20;

function decibels(
  t: Localizer,
  db: number,
  style: "symbol" | "verbose",
): string {
  return t.format("unit-decibel", {
    style,
    value: { number: db, maximumFractionDigits: 0 },
  });
}

/** The reading as the meter shows it (`symbol`) or as it is read out (`verbose`). */
export function readingText(
  t: Localizer,
  reading: Reading,
  style: "symbol" | "verbose",
): string {
  return t.format("ui-level-reading", {
    state: reading.kind,
    value: decibels(
      t,
      reading.kind === "level" ? reading.db : LEVEL_FLOOR_DB,
      style,
    ),
  });
}

/** The mark's word, or `null` without one. */
export function markText(t: Localizer, mark: LimitMark): string | null {
  return mark === "none" ? null : t.format("ui-level-mark", { state: mark });
}

/** The reading and the mark together, for the meter's value text. */
export function valueText(
  t: Localizer,
  reading: Reading,
  mark: LimitMark,
): string {
  const value = readingText(t, reading, "verbose");
  return mark === "none"
    ? value
    : t.format("ui-level-marked", { value, state: mark });
}

/** Whether the answer needs the volume: it can be why little or nothing is heard. */
export function asksVolume({ reading }: LevelAnswer): boolean {
  return reading.kind === "low" || reading.kind === "silent";
}

/**
 * The answer to "Say whether sound goes out, and its level". `device` is the output's name
 * and `volumeDb` the sonification volume, `null` when they are not known.
 */
export function answerText(
  t: Localizer,
  answer: LevelAnswer,
  device: string | null,
  volumeDb: number | null,
): string {
  const { reading, mark } = answer;
  const said: string[] = [];
  switch (reading.kind) {
    case "level":
      said.push(
        t.format("ui-level-answer-sending", {
          state: device === null ? "unnamed" : "named",
          device: device ?? "",
          side: answer.side,
          value: decibels(t, reading.db, "verbose"),
        }),
      );
      break;
    case "low":
      said.push(
        t.format("ui-level-answer-low", {
          value: decibels(t, LEVEL_FLOOR_DB, "verbose"),
        }),
      );
      break;
    case "silent":
      said.push(
        t.format("ui-level-answer-silent", {
          state: answer.live ? "live" : "playing",
          time: t.format("unit-second", {
            style: "verbose",
            value: { number: answer.silentS },
          }),
        }),
      );
      break;
    // Only about playback: a point cue can sound meanwhile, and no frame says so.
    case "stopped":
      return t.format("ui-level-answer", { state: reading.kind, name: "" });
    default:
      said.push(
        t.format("ui-level-answer", {
          state: reading.kind,
          name: t.format("command-mod-sonification"),
        }),
      );
  }
  if (asksVolume(answer) && volumeDb !== null && volumeDb <= LOW_VOLUME_DB) {
    said.push(
      t.format("ui-level-answer-volume", {
        value: decibels(t, volumeDb, "verbose"),
      }),
    );
  }
  if (mark !== "none") {
    said.push(t.format("ui-level-answer-limited", { state: mark }));
  }
  return said.join(" ");
}
