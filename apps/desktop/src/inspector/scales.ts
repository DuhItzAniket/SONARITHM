// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * The scale of a spec as the inspector shows and edits it (C04-T09; RFC-0004 §7, SDR-10):
 * its name, read and written. What a scale costs is the app core's to say (`music_scales`).
 */
import type { Json } from "./model.ts";

/** Where a spec has its scale. */
export const QUANTIZE = "/music/quantize";

/** The modes of a scale's name, as in the spec schema (a test compares them with the spec crate). */
export const SCALE_MODES = [
  "major",
  "minor",
  "harmonic minor",
  "melodic minor",
  "dorian",
  "phrygian",
  "lydian",
  "mixolydian",
  "locrian",
  "major pentatonic",
  "minor pentatonic",
  "blues",
  "whole tone",
  "chromatic",
] as const;
export type ScaleMode = (typeof SCALE_MODES)[number];

/** The notes a scale can start on, from C up, as they are written into the spec. */
export const TONICS = [
  "C",
  "C#",
  "D",
  "D#",
  "E",
  "F",
  "F#",
  "G",
  "G#",
  "A",
  "A#",
  "B",
] as const;
export type Tonic = (typeof TONICS)[number];

/** A spec's scale: one of the modes on a note, or another one that only the spec can state. */
export type MusicScale =
  | { readonly kind: "named"; readonly tonic: Tonic; readonly mode: ScaleMode }
  | { readonly kind: "custom" };

/** A note as {@link TONICS} has it: `Bb` is `A#`, the same key and pitch. */
function tonicOf(name: string): Tonic | undefined {
  const at = TONICS.indexOf(name.charAt(0) as Tonic);
  if (at < 0) return undefined;
  const sign = name.slice(1);
  const shift = sign === "" ? 0 : sign === "#" ? 1 : sign === "b" ? -1 : null;
  return shift === null ? undefined : TONICS[(at + shift + 12) % 12];
}

/** The scale written as `value` at `/music/quantize/scale`; `null` without one. */
export function scaleOf(value: Json | undefined): MusicScale | null {
  if (value === undefined) return null;
  if (typeof value === "string") {
    const [first = "", ...rest] = value.split(" ");
    const tonic = tonicOf(first);
    const mode = SCALE_MODES.find((each) => each === rest.join(" "));
    if (tonic !== undefined && mode !== undefined) {
      return { kind: "named", tonic, mode };
    }
  }
  return { kind: "custom" };
}
