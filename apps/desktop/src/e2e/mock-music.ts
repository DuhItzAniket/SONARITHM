// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { InstrumentInfo, ScaleInfo } from "@sonarithm/ipc";

import type { Json } from "../inspector/model.ts";
import { at } from "../inspector/model.ts";
import { scaleOf } from "../inspector/scales.ts";

/** The library as AXONOTE lists it (`sonarithm-axonote::instruments`). */
const LIBRARY: readonly InstrumentInfo[] = [
  ["mallet", ["SDR-29"], false],
  ["clarinet-like", ["SDR-22", "SDR-38"], true],
  ["sine", ["SDR-29"], false],
  ["square", ["SDR-29"], false],
  ["soft-pad", ["SDR-22", "SDR-38"], true],
].map(([name, rules, proposal]) => ({
  name: name as string,
  kind: "library",
  rules: rules as string[],
  proposal: proposal as boolean,
  default: name === "mallet",
}));

/** The instruments of `spec_effective`: the library's, then those of the spec. */
export function mockInstruments(spec: Json): InstrumentInfo[] {
  const own = (at(spec, "/instruments") ?? {}) as Record<
    string,
    { readonly kind?: string }
  >;
  return [
    ...LIBRARY.filter((each) => own[each.name] === undefined),
    ...Object.entries(own).map(([name, { kind = "" }]) => ({
      name,
      kind,
      rules: [],
      proposal: false,
      default: name === "mallet",
    })),
  ];
}

/** The degrees of the modes in semitones (RFC-0004 §7; `sonarithm-spec::v02::MODES`). */
const DEGREES: Readonly<Record<string, readonly number[]>> = {
  major: [0, 2, 4, 5, 7, 9, 11],
  minor: [0, 2, 3, 5, 7, 8, 10],
  "harmonic minor": [0, 2, 3, 5, 7, 8, 11],
  "melodic minor": [0, 2, 3, 5, 7, 9, 11],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  phrygian: [0, 1, 3, 5, 7, 8, 10],
  lydian: [0, 2, 4, 6, 7, 9, 11],
  mixolydian: [0, 2, 4, 5, 7, 9, 10],
  locrian: [0, 1, 3, 5, 6, 8, 10],
  "major pentatonic": [0, 2, 4, 7, 9],
  "minor pentatonic": [0, 3, 5, 7, 10],
  blues: [0, 3, 5, 6, 7, 10],
  "whole tone": [0, 2, 4, 6, 8, 10],
  chromatic: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
};
const KEYS = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/** `Scale::cost_within` for twelve equal steps, in cents from A4. */
function cost(
  name: string,
  tonic: string,
  mode: string,
  low: number,
  high: number,
): ScaleInfo {
  const from = (KEYS.indexOf(tonic) - 9) * 100;
  const pitches = Array.from({ length: 13 }, (_, i) => i - 6)
    .flatMap((octave) =>
      (DEGREES[mode] ?? []).map((step) => from + octave * 1200 + step * 100),
    )
    .filter((pitch) => pitch >= low && pitch <= high);
  const [first] = pitches;
  const last = pitches.at(-1);
  if (first === undefined || last === undefined) {
    return { name, pitches: 0, largestShiftCents: 0, sameWithin: null };
  }
  const borders = [
    low,
    ...pitches.slice(1).map((pitch, i) => (pitch + (pitches[i] ?? 0)) / 2),
    high,
  ];
  const widths = borders.slice(1).map((end, i) => end - (borders[i] ?? 0));
  const shifts = pitches.flatMap((pitch, i) => [
    pitch - (borders[i] ?? 0),
    (borders[i + 1] ?? 0) - pitch,
  ]);
  return {
    name,
    pitches: pitches.length,
    largestShiftCents: Math.max(...shifts),
    sameWithin: Math.max(...widths) / (high - low),
  };
}

/** `music_scales` for the track `id` of the effective `spec`, for a range in hertz. */
export function mockScales(spec: Json, id: string, tonic: string) {
  const tracks = (at(spec, "/tracks") ?? []) as readonly {
    readonly id?: string;
    readonly channels?: {
      readonly pitch?: { readonly range?: { readonly hz?: number[] } };
    };
  }[];
  const range = tracks.find((track) => track.id === id)?.channels?.pitch?.range;
  const [lowHz = 400, highHz = 1400] = range?.hz ?? [];
  const cents = (hz: number) => 1200 * Math.log2(hz / 440);
  const of = (name: string, key: string, mode: string) =>
    cost(name, key, mode, cents(lowHz), cents(highHz));
  const written = at(spec, "/music/quantize/scale");
  const scale = scaleOf(written);
  return {
    reply: "music_scales" as const,
    lowHz,
    highHz,
    scales: Object.keys(DEGREES).map((mode) => of(mode, tonic, mode)),
    current:
      scale?.kind === "named"
        ? of(written as string, scale.tonic, scale.mode)
        : null,
  };
}
