// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * The inspector's model (B05-T02): the spec as the compiler reads it (`spec_effective`) turned
 * into what each control shows, and each control change turned into one JSON Patch against the
 * session's spec (`spec_apply`). Pure, so the round trip is tested in Node.
 *
 * Defaults are never computed here: a value that came from a default carries the rules the
 * app core reported for its pointer (AGENTS rule 5), and resetting it removes the key, so the
 * compiler's default applies again.
 */

import type { MusicScale } from "./scales.ts";
import { QUANTIZE, scaleOf } from "./scales.ts";

/** A JSON value. */
export type Json =
  | null
  | boolean
  | number
  | string
  | readonly Json[]
  | { readonly [key: string]: Json };

/** One JSON Patch operation (RFC 6902), as `spec_apply` takes it. */
export type PatchOp =
  | { readonly op: "add"; readonly path: string; readonly value: Json }
  | { readonly op: "remove"; readonly path: string };

/** What the app core says about the effective spec (the parts the model reads). */
export interface EffectiveInput {
  readonly text: string | null;
  readonly defaults: readonly {
    readonly pointer: string;
    readonly rules: readonly string[];
  }[];
  readonly migrated: boolean;
  /** The instruments a track can name (C04-T09). */
  readonly instruments: readonly {
    readonly name: string;
    readonly rules: readonly string[];
    readonly default: boolean;
  }[];
}

/** A value the inspector shows, where it lives, and the rules of its default if it is one. */
export interface Setting<T> {
  readonly value: T;
  readonly pointer: string;
  /** The default's rules (`["SDR-08"]`), or `null` when the spec writes the value. */
  readonly defaultRules: readonly string[] | null;
  /**
   * The part of the spec that the default fills in, and that a reset takes away: the pointer
   * itself, or a whole object, such as the pace, which the spec does not take empty.
   */
  readonly whole: string;
  /** The profile that fills the value in, over the default (see `withProfile`). */
  readonly profile?: "you" | "project";
}

/** A channel range: the unit key (`hz`) or `null` for a plain `[low, high]`. */
export interface RangeValue {
  readonly unit: string | null;
  readonly low: number;
  readonly high: number;
}

export interface ChannelModel {
  /** The channel's key, such as `pitch`. */
  readonly name: string;
  readonly pointer: string;
  readonly field: Setting<string | null>;
  readonly range: Setting<RangeValue> | null;
  readonly polarity: Setting<string> | null;
  readonly scaleType: Setting<string> | null;
  readonly space: Setting<string> | null;
}

export interface TrackModel {
  readonly index: number;
  readonly id: string;
  readonly mark: Setting<string>;
  /** What plays it; without a name in the spec the default (SDR-29). */
  readonly instrument: Setting<string>;
  readonly channels: readonly ChannelModel[];
}

export interface FieldModel {
  readonly name: string;
  readonly concept: Setting<string | null>;
}

export interface InspectorModel {
  readonly tracks: readonly TrackModel[];
  readonly fields: readonly FieldModel[];
  readonly ticks: Setting<string> | null;
  readonly reference: Setting<string> | null;
  readonly pointsPerSecond: Setting<number> | null;
  readonly mode: Setting<string>;
  /** The scale that pitches snap to, `null` without one (SDR-10; C04-T09). */
  readonly scale: MusicScale | null;
  /** Whether the spec has a tuning of its own for the scale. */
  readonly ownTuning: boolean;
  /** Whether edits can be patched: not for a spec migrated in memory (ADR-0017). */
  readonly editable: boolean;
}

/** The spec schema's choices (a test checks them against `schemas/`). */
export const MARKS = [
  "tone",
  "glide",
  "grain",
  "audify",
  "sample",
  "model",
  "auto",
] as const;
export const POLARITIES = ["auto", "positive", "negative"] as const;
export const SCALE_TYPES = [
  "linear",
  "log",
  "symlog",
  "sqrt",
  "pow",
  "psychophysical",
  "quantile",
  "band",
  "ordinal",
] as const;
export const PITCH_SPACES = [
  "log-frequency",
  "linear-frequency",
  "mel",
  "erb",
  "bark",
] as const;
export const REFERENCE_KINDS = [
  "none",
  "dynamic-extreme",
  "static-value",
  "zero-line",
] as const;
export const TOGGLES = ["auto", "on", "off"] as const;

/** The channels in the order of the spec's `Channels`. */
const CHANNEL_ORDER = [
  "pitch",
  "duration",
  "taps",
  "loudness",
  "pan",
  "timbre",
  "brightness",
  "rate",
  "density",
] as const;

/** A JSON pointer (RFC 6901) of `parts`. */
export function pointer(...parts: readonly (string | number)[]): string {
  return parts
    .map(
      (part) => `/${String(part).replaceAll("~", "~0").replaceAll("/", "~1")}`,
    )
    .join("");
}

function segments(path: string): string[] {
  return path === ""
    ? []
    : path
        .slice(1)
        .split("/")
        .map((part) => part.replaceAll("~1", "/").replaceAll("~0", "~"));
}

function isObject(
  value: Json | undefined,
): value is Readonly<Record<string, Json>> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** The value at `path` in `document`, or `undefined`. */
export function at(document: Json, path: string): Json | undefined {
  let current: Json | undefined = document;
  for (const part of segments(path)) {
    if (Array.isArray(current)) {
      current = (current as readonly Json[])[Number(part)];
    } else if (isObject(current)) {
      current = current[part];
    } else {
      return undefined;
    }
  }
  return current;
}

export function rangeOf(value: Json | undefined): RangeValue | null {
  const pair = (v: Json | undefined): [number, number] | null =>
    Array.isArray(v) &&
    v.length === 2 &&
    typeof v[0] === "number" &&
    typeof v[1] === "number"
      ? [v[0], v[1]]
      : null;
  const plain = pair(value);
  if (plain !== null) return { unit: null, low: plain[0], high: plain[1] };
  if (isObject(value)) {
    const [unit] = Object.keys(value);
    const tagged = unit === undefined ? null : pair(value[unit]);
    if (unit !== undefined && tagged !== null) {
      return { unit, low: tagged[0], high: tagged[1] };
    }
  }
  return null;
}

/** The JSON a range is written as. */
export function rangeJson(range: RangeValue): Json {
  return range.unit === null
    ? [range.low, range.high]
    : { [range.unit]: [range.low, range.high] };
}

/** The model of an effective spec, or `null` when there is none to show. */
export function inspectorModel(
  effective: EffectiveInput,
  dataFields: readonly string[],
): InspectorModel | null {
  if (effective.text === null) return null;
  let spec: Json;
  try {
    spec = JSON.parse(effective.text) as Json;
  } catch {
    return null;
  }
  const rules = new Map(effective.defaults.map((d) => [d.pointer, d.rules]));
  function setting<T>(path: string, value: T, whole = path): Setting<T> {
    const defaultRules = rules.get(whole) ?? null;
    return { value, pointer: path, defaultRules, whole };
  }
  const text = (path: string): string | null => {
    const value = at(spec, path);
    return typeof value === "string" ? value : null;
  };

  // The encoder and not `apply_defaults` fills this one in, so it is not in the text.
  const usual = effective.instruments.find((each) => each.default);
  const instrumentOf = (path: string): Setting<string> => {
    const written = text(path);
    return {
      value: written ?? usual?.name ?? "",
      pointer: path,
      defaultRules: written === null ? (usual?.rules ?? []) : null,
      whole: path,
    };
  };

  const tracks: TrackModel[] = [];
  const trackList = at(spec, "/tracks");
  (Array.isArray(trackList) ? (trackList as readonly Json[]) : []).forEach(
    (_, index) => {
      const base = pointer("tracks", index);
      const channels: ChannelModel[] = [];
      const written = at(spec, `${base}/channels`);
      for (const name of CHANNEL_ORDER) {
        const channel = isObject(written) ? written[name] : undefined;
        if (!isObject(channel)) continue;
        const cp = `${base}/channels/${name}`;
        const range = rangeOf(channel.range);
        channels.push({
          name,
          pointer: cp,
          field: setting(
            `${cp}/field`,
            typeof channel.field === "string" ? channel.field : null,
          ),
          range: range === null ? null : setting(`${cp}/range`, range),
          polarity:
            typeof channel.polarity === "string"
              ? setting(`${cp}/polarity`, channel.polarity)
              : null,
          scaleType:
            text(`${cp}/scale/type`) === null
              ? null
              : setting(
                  `${cp}/scale/type`,
                  text(`${cp}/scale/type`) ?? "linear",
                ),
          space:
            typeof channel.space === "string"
              ? setting(`${cp}/space`, channel.space)
              : null,
        });
      }
      tracks.push({
        index,
        id: text(`${base}/id`) ?? String(index + 1),
        mark: setting(`${base}/mark`, text(`${base}/mark`) ?? "tone"),
        instrument: instrumentOf(`${base}/instrument`),
        channels,
      });
    },
  );

  const declared = at(spec, "/data/fields");
  const names = [
    ...new Set([
      ...dataFields,
      ...(isObject(declared) ? Object.keys(declared) : []),
    ]),
  ];
  const fields = names.map((name) => ({
    name,
    concept: setting(
      pointer("data", "fields", name, "concept"),
      text(pointer("data", "fields", name, "concept")),
    ),
  }));

  const ticks = at(spec, "/context/ticks/enabled");
  const pace = at(spec, "/substrate/time/pace/pointsPerSecond");
  const reference = text("/context/reference/kind");
  return {
    tracks,
    fields,
    ticks:
      ticks === undefined
        ? null
        : setting(
            "/context/ticks/enabled",
            ticks === true ? "on" : ticks === false ? "off" : "auto",
          ),
    reference:
      reference === null
        ? null
        : setting("/context/reference/kind", reference, "/context/reference"),
    pointsPerSecond:
      typeof pace === "number"
        ? setting(
            "/substrate/time/pace/pointsPerSecond",
            pace,
            "/substrate/time/pace",
          )
        : null,
    mode: setting("/mode", text("/mode") ?? "analysis"),
    scale: scaleOf(at(spec, `${QUANTIZE}/scale`)),
    ownTuning: isObject(at(spec, `${QUANTIZE}/tuning`)),
    editable: !effective.migrated,
  };
}

/** The JSON a ticks choice is written as. */
export function toggleJson(choice: string): Json {
  return choice === "on" ? true : choice === "off" ? false : "auto";
}

/**
 * The patch that writes `value` at `path` in the session's spec: one `add`, at the first
 * part of the path the spec does not have yet, with the rest built inside it.
 */
export function setPatch(session: Json, path: string, value: Json): PatchOp[] {
  const parts = segments(path);
  for (let depth = 0; depth < parts.length; depth += 1) {
    const prefix = `/${parts
      .slice(0, depth + 1)
      .map((p) => p.replaceAll("~", "~0").replaceAll("/", "~1"))
      .join("/")}`;
    if (at(session, prefix) === undefined) {
      const built = parts
        .slice(depth + 1)
        .reduceRight<Json>((inner, key) => ({ [key]: inner }), value);
      return [{ op: "add", path: prefix, value: built }];
    }
  }
  return [{ op: "add", path, value }];
}

/** The only channel that the `audify` mark takes (`SNR-SPEC-022` for another; 04 §5.3). */
const AUDIFY_CHANNELS: readonly string[] = ["loudness"];

/** What {@link markPatch} removes from a track, for the words that say so. */
export interface MarkRemovals {
  /** The channels' keys, such as `pitch`. */
  readonly channels: readonly string[];
  /** Whether the settings of an audification, its speed-up, were removed. */
  readonly audify: boolean;
}

/**
 * The patch that sets the mark of track `index`, with what the spec would then be refused for
 * (F-324): an audification takes no channel but loudness, and no other mark takes the
 * settings of one. One edit, so one Undo brings all of it back.
 */
export function markPatch(
  session: Json,
  index: number,
  mark: string,
): { readonly patch: PatchOp[]; readonly removed: MarkRemovals } {
  const track = pointer("tracks", index);
  const written = at(session, `${track}/channels`);
  const names = isObject(written) ? Object.keys(written) : [];
  const channels =
    mark === "audify"
      ? names.filter((name) => !AUDIFY_CHANNELS.includes(name))
      : [];
  const audify =
    mark !== "audify" && at(session, `${track}/audify`) !== undefined;
  return {
    patch: [
      ...setPatch(session, `${track}/mark`, mark),
      ...(channels.length > 0 && channels.length === names.length
        ? resetPatch(session, `${track}/channels`)
        : channels.flatMap((name) =>
            resetPatch(session, `${track}${pointer("channels", name)}`),
          )),
      ...(audify ? resetPatch(session, `${track}/audify`) : []),
    ],
    removed: { channels, audify },
  };
}

/** The patch that removes the value at `path`, so its default applies again; empty if absent. */
export function resetPatch(session: Json, path: string): PatchOp[] {
  return at(session, path) === undefined ? [] : [{ op: "remove", path }];
}

/** The patch that takes the scale away, and with it a `music` that has nothing else. */
export function noScalePatch(session: Json): PatchOp[] {
  const music = at(session, "/music");
  const alone =
    isObject(music) && Object.keys(music).every((key) => key === "quantize");
  return resetPatch(session, alone ? "/music" : QUANTIZE);
}

/** Applies a patch made by {@link setPatch} or {@link resetPatch} (for tests and checks). */
export function applyPatch(document: Json, patch: readonly PatchOp[]): Json {
  let result: Json = structuredClone(document);
  for (const op of patch) {
    const parts = segments(op.path);
    const last = parts.pop();
    if (last === undefined) {
      result = op.op === "add" ? op.value : null;
      continue;
    }
    const parent = at(
      result,
      `/${parts.map((p) => p.replaceAll("~", "~0").replaceAll("/", "~1")).join("/")}`.replace(
        /^\/$/,
        "",
      ),
    );
    if (Array.isArray(parent)) {
      const list = parent as Json[];
      if (op.op === "add")
        list.splice(last === "-" ? list.length : Number(last), 0, op.value);
      else list.splice(Number(last), 1);
    } else if (isObject(parent)) {
      const object = parent as Record<string, Json>;
      if (op.op === "add") object[last] = op.value;
      else Reflect.deleteProperty(object, last);
    }
  }
  return result;
}
