// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Client } from "@sonarithm/ipc";

import type { Announcer } from "../announcer/announcer.ts";
import { useCommand } from "../commands/context.tsx";
import { useLocalizer } from "../i18n.ts";
import { changeSettings } from "../preferences/settings.ts";
import { stepVolume } from "./volume.ts";

/**
 * "Louder" and "Softer" (B07-T01): SONARITHM's own volume, 2 dB at a time (HS-06), also while
 * the data plays. Each says the volume it gave; at the end of the range it says that.
 */
export function VolumeCommands({
  client,
  announcer,
  onVolumeChange,
}: {
  readonly client: Client | null;
  readonly announcer: Announcer;
  /** The volume is another one now. */
  readonly onVolumeChange: () => void;
}) {
  const t = useLocalizer();
  const change = (direction: -1 | 1) => {
    if (client === null) return;
    let end: ReturnType<typeof stepVolume>["end"] = null;
    let before = 0;
    changeSettings(client, (current) => {
      before = current.audio.volumeDb;
      const next = stepVolume(before, direction);
      end = next.end;
      return {
        ...current,
        audio: { ...current.audio, volumeDb: next.volumeDb },
      };
    }).then(
      ({ audio }) => {
        if (audio.volumeDb !== before) onVolumeChange();
        announcer.announce({
          text: t.format(
            end === null ? "tutorial-volume" : `tutorial-volume-${end}`,
            {
              value: t.format("unit-decibel", {
                style: "verbose",
                value: { number: audio.volumeDb, maximumFractionDigits: 0 },
              }),
            },
          ),
          assertive: false,
          // The next step makes it stale; the history keeps one entry for a held button.
          live: "volume",
        });
      },
      (error: unknown) => {
        announcer.announce({
          text: error instanceof Error ? error.message : String(error),
          assertive: true,
        });
      },
    );
  };
  useCommand("transport.louder", () => {
    change(1);
  });
  useCommand("transport.softer", () => {
    change(-1);
  });
  return null;
}
