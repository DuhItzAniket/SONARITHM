// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type {
  CursorState,
  EffectiveSetting,
  Profile,
  ProfileInfo,
} from "@sonarithm/ipc";

import { flippedFields } from "./model.ts";

/** The profile in use with what it holds, and the settings in effect. */
export interface InUse {
  readonly info: ProfileInfo | null;
  readonly profile: Profile | null;
  readonly effective: readonly EffectiveSetting[];
}

export type Direction = "positive" | "negative";

/** What a profile makes of one field's polarity (ADR-0020 §3). */
export interface FieldPolarity {
  /** Whether the listener's own profile flips the field. */
  readonly flipped: boolean;
  /**
   * What sounds, when a profile decides it: by a flip or for the field's concept. `null`
   * when the spec alone does.
   */
  readonly decided: {
    readonly direction: Direction;
    readonly by: "you" | "project";
  } | null;
}

/** What the profiles make of `field`, from the settings in effect. */
export function polarityOf(inUse: InUse | null, field: string): FieldPolarity {
  const flipped = flippedFields(inUse?.profile ?? null).includes(field);
  const setting = inUse?.effective.find(
    ({ key }) => key === `sound.polarity.${field}`,
  );
  const direction = setting?.value;
  if (
    setting === undefined ||
    (setting.layer !== "profile" && setting.layer !== "project") ||
    (direction !== "positive" && direction !== "negative")
  ) {
    return { flipped, decided: null };
  }
  return {
    flipped,
    decided: { direction, by: setting.layer === "project" ? "project" : "you" },
  };
}

const sounds = (direction: Direction) =>
  direction === "positive" ? "higher" : "lower";

/**
 * What the pitch of `field` does, in words, when a profile decides it; `null` when the spec
 * alone does and the Inspector's own sentence holds. `stated` is what the spec asks for.
 */
export function effectText(
  t: Localizer,
  field: string,
  stated: Direction,
  { decided }: FieldPolarity,
): string | null {
  if (decided === null) return null;
  const { direction, by } = decided;
  return direction === stated
    ? t.format("ui-flip-concept", { sounds: sounds(direction), by })
    : t.format("ui-flip-effect", {
        sounds: sounds(direction),
        says: sounds(stated),
        by,
        field,
      });
}

/** What a flip of `field` did, in one sentence for both facts of the first one. */
export function flipSpeech(
  t: Localizer,
  field: string,
  before: InUse,
  after: InUse,
): string {
  const name = after.info?.name ?? "";
  const { flipped, decided } = polarityOf(after, field);
  return flipped
    ? t.format("ui-flip-on", {
        field,
        name,
        sounds: sounds(decided?.direction ?? "negative"),
        copied: before.info?.id === after.info?.id ? "no" : "yes",
      })
    : t.format("ui-flip-off", { field, name });
}

/** The field to flip for the current series, or why there is none. */
export type FlipTarget =
  { readonly field: string } | { readonly none: "nothing" | "which" };

/**
 * The pitch's field of the series the cursor is on. The path names a series by its label,
 * which is its track's title, ID or field; with one pitch field in the spec, no cursor is
 * needed.
 */
export function flipTarget(
  text: string | null,
  cursor: CursorState | null,
): FlipTarget {
  let tracks: readonly {
    readonly id?: unknown;
    readonly title?: unknown;
    readonly channels?: { readonly pitch?: { readonly field?: unknown } };
  }[] = [];
  try {
    const spec = JSON.parse(text ?? "null") as {
      readonly tracks?: typeof tracks;
    } | null;
    tracks = spec?.tracks ?? [];
  } catch {
    // A text that is not a spec has nothing to flip.
  }
  const pitched = tracks.flatMap(({ id, title, channels }) => {
    const field = channels?.pitch?.field;
    return typeof field === "string" ? [{ id, title, field }] : [];
  });
  const [first] = pitched;
  if (first === undefined) return { none: "nothing" };
  if (pitched.every(({ field }) => field === first.field)) {
    return { field: first.field };
  }
  const label = cursor?.path.find(({ level }) => level === "series")?.label;
  const named = pitched.filter(
    ({ id, title, field }) =>
      label !== undefined && [id, title, field].includes(label),
  );
  return named.length === 1 && named[0] !== undefined
    ? { field: named[0].field }
    : { none: "which" };
}
