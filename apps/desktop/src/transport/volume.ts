// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/** The range of SONARITHM's own volume in the settings, in dB. */
const LOWEST_DB = -60;
const HIGHEST_DB = 0;
/** One step louder or softer: at most 2 dB (sound-design HS-06, a proposal). */
export const VOLUME_STEP_DB = 2;

/** The volume one step louder (1) or softer (-1), and whether that is the end of the range. */
export function stepVolume(
  volumeDb: number,
  direction: -1 | 1,
): { readonly volumeDb: number; readonly end: "highest" | "lowest" | null } {
  const next = Math.min(
    HIGHEST_DB,
    Math.max(LOWEST_DB, volumeDb + direction * VOLUME_STEP_DB),
  );
  return {
    volumeDb: next,
    end: next >= HIGHEST_DB ? "highest" : next <= LOWEST_DB ? "lowest" : null,
  };
}
