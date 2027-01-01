// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { EffectiveSetting } from "@sonarithm/ipc";

import type { InspectorModel, Json, Setting } from "./model.ts";
import { rangeOf } from "./model.ts";

/**
 * The model with what a profile fills in where the spec is open (ADR-0020 §3, SDR-38): the
 * instrument, the pitch range, the rate, the ticks and the reference tone. The compiler gets those values and
 * not its defaults, so the Inspector shows them, and that they are not the spec's.
 */
export function withProfile(
  model: InspectorModel,
  effective: readonly EffectiveSetting[],
): InspectorModel {
  const held = <T>(
    setting: Setting<T> | null,
    key: string,
    read: (value: Json) => T | null,
  ): Setting<T> | null => {
    // What the spec writes wins over every profile.
    if (setting === null || setting.defaultRules === null) return setting;
    const found = effective.find((each) => each.key === key);
    if (found?.layer !== "profile" && found?.layer !== "project") {
      return setting;
    }
    const value = read(found.value as Json);
    return value === null
      ? setting
      : {
          ...setting,
          value,
          profile: found.layer === "project" ? "project" : "you",
        };
  };
  return {
    ...model,
    tracks: model.tracks.map((track) => ({
      ...track,
      instrument:
        held(track.instrument, `sound.timbre.${track.id}`, (v) =>
          typeof v === "string" ? v : null,
        ) ?? track.instrument,
      channels: track.channels.map((channel) =>
        channel.name === "pitch"
          ? {
              ...channel,
              range: held(channel.range, `sound.pitchRange.${track.id}`, (v) =>
                rangeOf(v),
              ),
            }
          : channel,
      ),
    })),
    pointsPerSecond: held(model.pointsPerSecond, "sound.pace", (v) => {
      const rate = (v as { readonly pointsPerSecond?: unknown } | null)
        ?.pointsPerSecond;
      return typeof rate === "number" ? rate : null;
    }),
    ticks: held(model.ticks, "sound.context.ticks", (v) =>
      typeof v === "boolean" ? (v ? "on" : "off") : null,
    ),
    reference: held(model.reference, "sound.context.referenceTone", (v) =>
      typeof v === "string" ? v : null,
    ),
  };
}
