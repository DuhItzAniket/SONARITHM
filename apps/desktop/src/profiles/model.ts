// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Localizer } from "@sonarithm/i18n";
import type {
  EffectiveSetting,
  PartName,
  PartOrder,
  Profile,
  SoundPrefs,
} from "@sonarithm/ipc";

/** The app core's prefix for the built-in presets' IDs (ADR-0020 §2). */
const PRESET_PREFIX = "preset:";
/** The ID of the profile that a project carries. */
export const PROJECT_ID = "project";

export function isPreset(id: string): boolean {
  return id.startsWith(PRESET_PREFIX);
}

/** The instruments that have texts here; the app core says which ones there are (SDR-29). */
export const INSTRUMENTS = [
  "mallet",
  "clarinet-like",
  "sine",
  "square",
  "soft-pad",
] as const;

/** The default pitch range in Hz (SDR-08), where one's own range starts. */
export const DEFAULT_RANGE = [400, 1400] as const;
/** What the app core accepts of a profile's range (`profile::validate`). */
export const RANGE_LIMITS = [20, 20_000] as const;
/** The default rate in points per second (SDR-19: 2 to 4), where one's own rate starts. */
export const DEFAULT_PACE = 3;
/** The slowest rate offered, as in the Inspector: the app core accepts any above 0. */
export const MIN_PACE = 0.01;
/** The fastest rate the app core accepts. */
export const MAX_PACE = 100;
/** A value is shown and said as it is kept, not rounded without a word (F-351). */
const EXACT = { maximumFractionDigits: 15 } as const;

/** AUDAXIS's own orders (`announce::Settings::default`; A11Y-12). */
export const USUAL_ORDER: PartOrder = {
  terse: ["level", "value", "x", "tags", "provenance"],
  verbose: [
    "level",
    "series",
    "x",
    "value",
    "position",
    "tags",
    "provenance",
    "hint",
  ],
};

/** A new, empty profile. */
export function emptyProfile(name: string): Profile {
  return {
    format: "sonarithm-profile",
    formatVersion: "1.0",
    name,
    sound: {},
    interaction: {},
  };
}

/** `profile` with its sound preferences changed; `null` takes one away. */
export function withSound(profile: Profile, change: SoundPrefs): Profile {
  const sound = Object.fromEntries(
    Object.entries({ ...profile.sound, ...change }).filter(
      ([, value]) => value !== null,
    ),
  ) as SoundPrefs;
  return { ...profile, sound };
}

/** `profile` with another order of the parts, or the usual one for `null`. */
export function withOrder(profile: Profile, order: PartOrder | null): Profile {
  const interaction = { ...profile.interaction };
  delete interaction.partOrder;
  return {
    ...profile,
    interaction:
      order === null ? interaction : { ...interaction, partOrder: order },
  };
}

/** The fields the profile flips, in order. */
export function flippedFields(profile: Profile | null): readonly string[] {
  return profile?.sound.polarity?.flippedFields ?? [];
}

/** `profile` that no longer flips `field`. */
export function withoutFlip(profile: Profile, field: string): Profile {
  const { polarity } = profile.sound;
  if (!polarity) return profile;
  const flipped = flippedFields(profile).filter((name) => name !== field);
  const rest = { ...polarity };
  delete rest.flippedFields;
  const next =
    flipped.length > 0 ? { ...rest, flippedFields: flipped } : { ...rest };
  return withSound(profile, {
    polarity:
      flipped.length > 0 || Object.keys(rest.concepts ?? {}).length > 0
        ? next
        : null,
  });
}

/** Whether two profiles make the same sound, so that no compile is needed. */
export function sameSound(a: Profile | null, b: Profile | null): boolean {
  const key = (profile: Profile | null) =>
    JSON.stringify(profile?.sound ?? {}, (_, value: unknown) =>
      value !== null && typeof value === "object" && !Array.isArray(value)
        ? Object.fromEntries(
            Object.entries(value).toSorted(([x], [y]) => (x < y ? -1 : 1)),
          )
        : value,
    );
  return key(a) === key(b);
}

/** Whether the settings in effect have speech on; missing means on. */
export function speaks(settings: readonly EffectiveSetting[]): boolean {
  return (
    settings.find((s) => s.key === "interaction.modalities.speech")?.value !==
    false
  );
}

/** Whether choosing `profile` turns speech off, unless something above it says otherwise. */
export function turnsSpeechOff(profile: Profile): boolean {
  return profile.interaction.modalities?.speech === false;
}

export function instrumentName(t: Localizer, id: string): string {
  // A profile from elsewhere can name an instrument this app does not have.
  return (INSTRUMENTS as readonly string[]).includes(id)
    ? t.format(`ui-profile-instrument-${id}`)
    : id;
}

export function hertz(
  t: Localizer,
  value: number,
  style: "symbol" | "verbose" = "symbol",
): string {
  return t.format("unit-hertz", { style, value: { number: value, ...EXACT } });
}

export function pointsPerSecond(t: Localizer, value: number): string {
  return t.format("ui-inspector-pace-value", {
    value: { number: value, ...EXACT },
  });
}

/** `value` alone, for a field whose label has the unit. */
export function plain(t: Localizer, value: number): string {
  return t
    .format("unit-other", { value: { number: value, ...EXACT }, unit: "" })
    .trim();
}

export function partName(t: Localizer, part: PartName): string {
  return t.format(`ui-part-${part}`);
}

function list(t: Localizer, names: readonly string[]): string {
  return new Intl.ListFormat(t.locale, { type: "unit" }).format(names);
}

/** One thing a profile sets, in words, and what holds instead of it, if anything does. */
export interface Line {
  readonly key: string;
  readonly text: string;
  /** Whether the listener's own toggle holds instead: `choices_reset` gives it back. */
  readonly byYou: boolean;
}

/**
 * What `profile` sets, one line for each value, and which of them do not hold now
 * (`settings_effective`; 12 §3): the listener's own toggles, the project's profile and the
 * spec are above a profile.
 */
export function linesOf(
  t: Localizer,
  profile: Profile,
  effective: readonly EffectiveSetting[],
): readonly Line[] {
  const { sound, interaction } = profile;
  const lines: Line[] = [];
  const onOff = (on: unknown) =>
    t.format(on === true ? "ui-profile-on" : "ui-profile-off");
  const add = (
    key: string,
    name: string,
    value: unknown,
    say: (value: never) => string,
    /** The profile's form of a value in effect, where the spec writes it differently. */
    read: (value: unknown) => unknown = (inEffect) => inEffect,
  ) => {
    if (value === null || value === undefined) return;
    const setting = t.format(name);
    const words = say(value as never);
    // The sound's settings are listed for each track.
    const above = effective.find(
      (s) =>
        (s.key === key || s.key.startsWith(`${key}.`)) &&
        (s.layer === "session" ||
          s.layer === "project" ||
          s.layer === "spec") &&
        JSON.stringify(read(s.value)) !== JSON.stringify(value),
    );
    const by =
      above === undefined
        ? null
        : above.layer === "session"
          ? "you"
          : above.layer === "project"
            ? "project"
            : "spec";
    lines.push({
      key,
      byYou: by === "you",
      text:
        by === null || above === undefined
          ? t.format("ui-profile-line", { setting, value: words })
          : t.format("ui-profile-line-overridden", {
              setting,
              value: words,
              by,
              actual: by === "spec" ? "" : say(read(above.value) as never),
            }),
    });
  };
  add("sound.timbre", "ui-profile-instrument", sound.timbre, (id: string) =>
    instrumentName(t, id),
  );
  add("sound.marks", "ui-profile-marks", sound.marks, (marks: string) =>
    t.format(`ui-profile-marks-${marks}`),
  );
  add(
    "sound.pitchRange",
    "ui-profile-range",
    sound.pitchRange,
    ({ hz }: { hz: [number, number] }) =>
      t.format("ui-profile-range-value", {
        low: hertz(t, hz[0]),
        high: hertz(t, hz[1]),
      }),
  );
  add(
    "sound.pace",
    "ui-profile-rate",
    sound.pace,
    (pace: { pointsPerSecond: number }) =>
      pointsPerSecond(t, pace.pointsPerSecond),
  );
  add("sound.context.ticks", "ui-profile-ticks", sound.context?.ticks, onOff);
  add(
    "sound.context.referenceTone",
    "ui-profile-reference",
    sound.context?.referenceTone,
    onOff,
    (kind) => (typeof kind === "string" ? kind !== "none" : kind),
  );
  add(
    "sound.context.spokenLegend",
    "ui-profile-legend",
    sound.context?.spokenLegend,
    onOff,
    (speak) => (typeof speak === "string" ? speak !== "off" : speak),
  );
  for (const [name, direction] of Object.entries(
    sound.polarity?.concepts ?? {},
  )) {
    lines.push({
      key: `sound.concept.${name}`,
      byYou: false,
      text: t.format("ui-profile-line", {
        setting: t.format("ui-profile-concept", { name }),
        value: t.format(`ui-profile-concept-${direction}`),
      }),
    });
  }
  const flipped = flippedFields(profile);
  if (flipped.length > 0) {
    add("sound.flipped", "ui-profile-flipped", flipped, (names: string[]) =>
      list(t, names),
    );
  }
  add(
    "interaction.modalities.speech",
    "ui-profile-speech",
    interaction.modalities?.speech,
    onOff,
  );
  add(
    "interaction.modalities.sonification",
    "ui-profile-sound",
    interaction.modalities?.sonification,
    onOff,
  );
  add(
    "interaction.modalities.braille",
    "ui-profile-braille",
    interaction.modalities?.braille,
    onOff,
  );
  add(
    "interaction.modalities.visual",
    "ui-profile-visual",
    interaction.modalities?.visual,
    onOff,
  );
  add(
    "interaction.verbosity",
    "ui-profile-verbosity",
    interaction.verbosity,
    (verbosity: string) => t.format(`ui-profile-verbosity-${verbosity}`),
  );
  const { partOrder } = interaction;
  if (partOrder) {
    for (const verbosity of ["terse", "verbose"] as const) {
      lines.push({
        key: `interaction.partOrder.${verbosity}`,
        byYou: false,
        text: t.format("ui-profile-line", {
          setting: t.format(`ui-profile-order-${verbosity}`),
          value: list(
            t,
            partOrder[verbosity].map((part) => partName(t, part)),
          ),
        }),
      });
    }
  }
  add(
    "interaction.speech.route",
    "ui-profile-voice",
    interaction.speech?.route,
    (route: string) => t.format(`ui-profile-voice-${route}`),
  );
  add(
    "interaction.speech.duckInsteadOfPause",
    "ui-profile-duck",
    interaction.speech?.duckInsteadOfPause,
    (duck: boolean) => t.format(`ui-profile-duck-${duck ? "yes" : "no"}`),
  );
  add(
    "interaction.speech.rateWpm",
    "ui-profile-voice-rate",
    interaction.speech?.rateWpm,
    (rate: number) =>
      t.format("ui-profile-voice-rate-value", { count: { number: rate } }),
  );
  const keys = Object.keys(interaction.keymap ?? {}).length;
  if (keys > 0) {
    lines.push({
      key: "interaction.keymap",
      byYou: false,
      text: t.format("ui-profile-line", {
        setting: t.format("ui-profile-keys"),
        value: t.format("ui-profile-keys-value", { count: { number: keys } }),
      }),
    });
  }
  return lines;
}
