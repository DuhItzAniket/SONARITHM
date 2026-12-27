// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { EffectiveSetting } from "@sonarithm/ipc";

/**
 * Whether the visual highlight is on in the app core's effective settings (V, keyboard
 * §5.5, B03-T09). Missing means on: the default (A11Y-10).
 */
export function visualOn(settings: readonly EffectiveSetting[]): boolean {
  const visual = settings.find(
    (setting) => setting.key === "interaction.modalities.visual",
  );
  return visual?.value !== false;
}

/**
 * Whether speech is on in the app core's effective settings (T, keyboard §5.5, B03-T09).
 * Missing means on, so nobody is left in silence by a host that does not say.
 */
export function speechOn(settings: readonly EffectiveSetting[]): boolean {
  const speech = settings.find(
    (setting) => setting.key === "interaction.modalities.speech",
  );
  return speech?.value !== false;
}

/**
 * Whether sonification is on in the app core's effective settings (S, keyboard §5.5,
 * B03-T09). Missing means on: the default.
 */
export function sonificationOn(settings: readonly EffectiveSetting[]): boolean {
  const sonification = settings.find(
    (setting) => setting.key === "interaction.modalities.sonification",
  );
  return sonification?.value !== false;
}

/**
 * Whether braille output is on in the app core's effective settings (B, keyboard §5.5,
 * B03-T10). Missing means off: the braille field then says so instead of waiting.
 */
export function brailleOn(settings: readonly EffectiveSetting[]): boolean {
  const braille = settings.find(
    (setting) => setting.key === "interaction.modalities.braille",
  );
  return braille?.value === true;
}
