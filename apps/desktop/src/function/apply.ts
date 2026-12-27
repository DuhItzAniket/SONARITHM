// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Json, PatchOp } from "../inspector/model.ts";
import { setPatch } from "../inspector/model.ts";

/** An audification track of the session spec that k can be applied to. */
export interface AudifyTrack {
  /** Its index in `tracks`, for the patch's pointer. */
  readonly index: number;
  /** Its id, as the listener knows it. */
  readonly id: string;
}

const isObject = (
  value: Json | undefined,
): value is Readonly<Record<string, Json>> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/**
 * The tracks of `session` (the session spec, parsed) that audify `dataset`: tracks with
 * `mark: "audify"` in a spec whose source is that open dataset (C03-T08c). Empty when there
 * is no spec, the spec reads other data, or no track audifies.
 */
export function audifyTracks(session: Json, dataset: string): AudifyTrack[] {
  if (!isObject(session)) return [];
  const data = session.data;
  const source = isObject(data) ? data.source : undefined;
  if (!isObject(source) || source.kind !== "dataset" || source.id !== dataset) {
    return [];
  }
  const tracks = session.tracks;
  if (!Array.isArray(tracks)) return [];
  return (tracks as readonly Json[]).flatMap((track, index) =>
    isObject(track) && track.mark === "audify" && typeof track.id === "string"
      ? [{ index, id: track.id }]
      : [],
  );
}

/**
 * The spec of an audification of the open `dataset` at speed-up `k` (F-324). It names no
 * series and no time field: the app core then takes the ones that its calculator took, so the
 * sound is the one the readout is about. The rest is the app core's defaults.
 */
export function audifySpec(
  dataset: { readonly id: string; readonly name: string },
  k: number,
): string {
  return JSON.stringify(
    {
      specVersion: "0.4",
      name: dataset.name,
      data: { source: { kind: "dataset", id: dataset.id } },
      tracks: [{ id: "audification", mark: "audify", audify: { k } }],
    },
    null,
    2,
  );
}

/**
 * The patch that sets track `index`'s speed-up to `k` (`/tracks/<i>/audify/k`), building
 * `audify` if the track has none: one undoable `spec_apply` edit.
 */
export function kPatch(session: Json, index: number, k: number): PatchOp[] {
  return setPatch(session, `/tracks/${String(index)}/audify/k`, k);
}
