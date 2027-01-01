// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type { ReplyFor } from "@sonarithm/ipc";

/** What the app core says each scale costs. */
export type Scales = ReplyFor<"music_scales">;

/** A scale's cost in words (SDR-10); nothing while it is not known. */
export function costText(
  t: Localizer,
  scales: Scales | null,
): string | undefined {
  const cost = scales?.current;
  if (scales === null || cost === null || cost === undefined) return undefined;
  const whole = (value: number) => ({
    number: value,
    maximumFractionDigits: 0,
  });
  const range = { low: whole(scales.lowHz), high: whole(scales.highHz) };
  if (cost.pitches === 0) return t.format("ui-music-cost-none", range);
  return [
    t.format("ui-music-cost", { pitches: { number: cost.pitches }, ...range }),
    // Rounded up: values that are closer together than what is said can sound the same.
    ...(cost.sameWithin === null
      ? []
      : [
          t.format("ui-music-cost-same", {
            percent: { number: Math.ceil(cost.sameWithin * 100) },
          }),
        ]),
    t.format("ui-music-cost-shift", {
      cents: { number: Math.round(cost.largestShiftCents) },
    }),
  ].join(" ");
}
