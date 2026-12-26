// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client } from "@sonarithm/ipc";
import { LevelMeter } from "@sonarithm/ui";
import { useCallback, useSyncExternalStore } from "react";

import type { Announcer } from "../announcer/announcer.ts";
import { useCommand } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import type { LevelClock } from "./level.ts";
import { LEVEL_FLOOR_DB, followLevel } from "./level.ts";
import {
  answerText,
  asksVolume,
  markText,
  readingText,
  valueText,
} from "./level-text.ts";

/**
 * The output level (F-239): whether sound goes out, how loud it is, and whether the limiter
 * holds it down. It renders when a text changes, at most every 2 seconds for the number; the
 * bar moves outside React (09 §9).
 */
export function OutputLevel({ clock }: { readonly clock: LevelClock }) {
  const t = useLocalizer();
  const { reading, mark } = useSyncExternalStore(clock.subscribe, clock.shown);
  const follow = useCallback(
    (draw: (fraction: number) => void) => followLevel(clock, draw),
    [clock],
  );
  return (
    <LevelMeter
      label={t.format("ui-level")}
      minValue={LEVEL_FLOOR_DB}
      maxValue={0}
      value={reading.kind === "level" ? reading.db : LEVEL_FLOOR_DB}
      valueText={valueText(t, reading, mark)}
      reading={readingText(t, reading, "symbol")}
      mark={markText(t, mark)}
      follow={follow}
    />
  );
}

/**
 * "Say whether sound goes out, and its level" (`transport.level`): one answer to the user's
 * own question, from the 2 seconds before it. The frames themselves are never spoken
 * (ADR-0017 "Meter frames"). It is said over the sound (keyboard §9.2 item 4, INFER): the
 * question is about the sound that plays, so pausing it would answer another one.
 */
export function LevelCommand({
  clock,
  client,
  device,
  announcer,
}: {
  readonly clock: LevelClock;
  readonly client: Client | null;
  /** The output device's name, once it is open. */
  readonly device: string | null;
  readonly announcer: Announcer;
}) {
  const t = useLocalizer();
  useCommand("transport.level", () => {
    const answer = clock.ask(performance.now() / 1000);
    const say = (volumeDb: number | null) => {
      announcer.announce({
        text: answerText(t, answer, device, volumeDb),
        assertive: false,
        // Why nothing is heard is said with speech off too, as an unavailable Play is.
        error: answer.reading.kind !== "level",
        // The next question makes it stale while it waits; the history keeps each answer.
        passing: true,
      });
    };
    if (client === null || !asksVolume(answer)) {
      say(null);
      return;
    }
    client.call({ command: "settings_get" }).then(
      ({ audio }) => {
        say(audio.volumeDb);
      },
      () => {
        say(null);
      },
    );
  });
  return null;
}
