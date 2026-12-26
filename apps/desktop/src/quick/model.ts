// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { DatasetSummary, FieldSummary } from "@sonarithm/ipc";

import { readsDataset } from "../spec/recompile.ts";
import { streamRead } from "../streams/model.ts";

/**
 * "Choose what to hear" (11 §1): which fields `spec_quick` can take, and which it starts
 * with. The app core binds the fields and picks every sound default; this only offers what
 * it accepts (`sonarithm-data`'s slot rules, 03 §3.4).
 */

type Kind = "number" | "date" | "other";

/**
 * What a field holds: its field type, else its storage type, as `field_kind` in
 * `sonarithm-data` decides. Dates count as numbers there; here they are told apart, because
 * a date is something to play along, not something to hear.
 */
export function kindOf(field: FieldSummary): Kind {
  switch (field.fieldType) {
    case "quantitative":
      return "number";
    case "temporal":
      return "date";
    case "nominal":
    case "ordinal":
      return "other";
    default:
      if (/^(U?Int|Float|Decimal)\d/.test(field.dataType)) return "number";
      return /^(Date|Timestamp)/.test(field.dataType) ? "date" : "other";
  }
}

/** The fields to choose from, and the first choice. */
export interface Choices {
  /** The fields with numbers, in the data's order. */
  readonly values: readonly FieldSummary[];
  /** The fields to play along: numbers and dates. The chosen value is not one of them. */
  readonly along: readonly FieldSummary[];
  readonly value: string;
  readonly x: string;
}

/** Why nothing in the data can be heard from here. */
export type Refusal =
  | { readonly reason: "no-numbers" }
  /** `spec_quick` needs a second field to play the one along. */
  | { readonly reason: "one-field"; readonly field: string };

/** The field to play `value` along: the x axis, else a date, else the next number. */
export function alongFor(
  fields: readonly FieldSummary[],
  value: string,
): string | null {
  const free = fields.filter((f) => f.name !== value && kindOf(f) !== "other");
  const found =
    free.find((f) => f.role === "x") ??
    free.find((f) => kindOf(f) === "date") ??
    free.find((f) => f.role === null) ??
    free[0];
  return found?.name ?? null;
}

/**
 * The fields of `dataset` to choose from, with the ones a simple time series means: the
 * value is the y field, else the first number that is not the x axis. That is how the app
 * core's template binds them itself, except that a date is preferred for x.
 */
export function choicesOf(
  dataset: DatasetSummary,
): { readonly choices: Choices } | { readonly refusal: Refusal } {
  const { fields } = dataset;
  const values = fields.filter((f) => kindOf(f) === "number");
  const first = values[0];
  if (first === undefined) return { refusal: { reason: "no-numbers" } };
  const along = fields.filter((f) => kindOf(f) !== "other");
  if (along.length < 2) {
    return { refusal: { reason: "one-field", field: first.name } };
  }
  const y = values.find((f) => f.role === "y");
  // What plays along if nothing is chosen: never the y field.
  const x = alongFor(fields, y?.name ?? "");
  const rest = values.filter((f) => f.name !== x);
  const value = (y ?? rest.find((f) => f.role === null) ?? rest[0] ?? first)
    .name;
  return {
    choices: {
      values,
      along,
      value,
      x: x === null || x === value ? (alongFor(fields, value) ?? value) : x,
    },
  };
}

/** Why there is nothing to play or explore, or that it is not the data shown. */
export type Nothing =
  | "no-data"
  | "no-spec"
  | "not-compiled"
  | "other-data"
  | "live"
  /** The spec plays a live stream, and nobody listens to it now. */
  | "stream";

/** Whether `text` plays an open dataset other than `id`. */
function readsAnother(text: string, id: string): boolean {
  if (readsDataset(text, id)) return false;
  try {
    const spec = JSON.parse(text) as {
      data?: { source?: { kind?: unknown } | null } | null;
    } | null;
    return spec?.data?.source?.kind === "dataset";
  } catch {
    return false;
  }
}

/**
 * What stands between the person and the sound: `null` when the data shown can be played
 * and explored. `loaded` is whether the app core has a compiled Score; `undefined` before
 * it has said, when nothing is claimed.
 */
export function nothingYet(
  dataset: DatasetSummary | null,
  text: string | null,
  loaded: boolean | undefined,
  /** Whether a live stream is listened to: Play acts on it, and no view shows its rows. */
  live = false,
): Nothing | null {
  if (live) return "live";
  if (loaded === undefined) return null;
  if (!loaded) {
    if (text !== null) {
      return streamRead(text) === null ? "not-compiled" : "stream";
    }
    return dataset === null ? "no-data" : "no-spec";
  }
  // A Score of a file opened earlier stays until something else is chosen.
  return dataset !== null && text !== null && readsAnother(text, dataset.id)
    ? "other-data"
    : null;
}
