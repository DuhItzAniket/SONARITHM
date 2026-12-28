// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  DiagnosticInfo,
  EffectiveSetting,
  Layer,
  MockHandlers,
  Profile,
  ProfileInfo,
  Settings,
  SoundPrefs,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";

// The app core's own presets, so the two never drift apart.
import analyst from "../../../../crates/sonarithm-app/presets/analyst.json";
import blv from "../../../../crates/sonarithm-app/presets/blv-chart-reading.json";
import classroom from "../../../../crates/sonarithm-app/presets/classroom.json";
import monitoring from "../../../../crates/sonarithm-app/presets/monitoring.json";
import presentation from "../../../../crates/sonarithm-app/presets/presentation.json";

/**
 * The profile commands as the app core answers them (ADR-0020; `app/profiles.rs`), for
 * `mock-host.ts`: the presets, the user's profiles, the project's, the layers of the
 * effective settings, and no profile that leaves speech, sound and braille all off
 * (`SNR-APP-094`).
 */

const PRESETS: readonly (readonly [string, Profile])[] = [
  ["preset:blv-chart-reading", blv as Profile],
  ["preset:analyst", analyst as Profile],
  ["preset:classroom", classroom as Profile],
  ["preset:presentation", presentation],
  ["preset:monitoring", monitoring as Profile],
];
const PROJECT = "project";
const MODALITIES = ["sonification", "speech", "braille", "visual"] as const;

/** What the profiles need of the rest of the mock host. */
export interface ProfileSession {
  readonly settings: () => Settings;
  readonly setSettings: (next: Settings) => void;
  /** The applied spec's text. */
  readonly spec: () => string | null;
  readonly say: (text: string, assertive?: boolean) => void;
  /** Something changed that the outputs follow. */
  readonly changed: () => void;
  /** Compiles the applied spec, as `compile` does. */
  readonly compile: () => ReturnType<NonNullable<MockHandlers["compile"]>>;
}

/** {@link mockProfiles}. */
export interface MockProfiles {
  readonly handlers: MockHandlers;
  readonly effective: () => EffectiveSetting[];
  /** Refuses `settings` that would leave no output (`Silencer` in the app core). */
  readonly refuseSilence: (
    settings: Settings,
    way: "reset" | "settings",
  ) => void;
  /** The user's profile `id`, for tests. */
  readonly get: (id: string) => Profile | null;
  /** What `profile_export` wrote, by path. */
  readonly exported: Map<string, Profile>;
  /** Gives the open project a profile of its own, or none. */
  readonly setProject: (profile: Profile | null) => void;
}

function refuse(code: string, message: string): never {
  throw new IpcFailure({ code, message, hint: null, pointer: null });
}

const WAYS = {
  sound: "Turn the sound on first.",
  profile: "Choose a profile that leaves one of them on.",
  reset: "Choose another profile first.",
  settings: "Leave one of them on.",
} as const;

export function mockProfiles(session: ProfileSession): MockProfiles {
  /** The files a test imports: `window.__SONARITHM_MOCK_PROFILE_FILES__`, by path. */
  const files = () =>
    (Reflect.get(window, "__SONARITHM_MOCK_PROFILE_FILES__") as
      Readonly<Record<string, Profile | string>> | undefined) ?? {};
  const mine = new Map<string, Profile>(
    Object.entries(
      (Reflect.get(window, "__SONARITHM_MOCK_PROFILES__") as
        Readonly<Record<string, Profile>> | undefined) ?? {},
    ),
  );
  const exported = new Map<string, Profile>();
  let own =
    (Reflect.get(window, "__SONARITHM_MOCK_PROJECT_PROFILE__") as
      Profile | undefined) ?? null;

  const find = (id: string): Profile | null =>
    id === PROJECT
      ? own
      : (PRESETS.find(([preset]) => preset === id)?.[1] ??
        mine.get(id) ??
        null);
  const activeId = () => session.settings().activeProfile ?? null;
  const active = () => {
    const id = activeId();
    return id === null ? null : find(id);
  };
  const known = (id: string): Profile =>
    find(id) ??
    refuse(
      "SNR-APP-083",
      `No profile has the ID ${id}, or it cannot be changed.`,
    );

  /** The value on top, and its layer; the app core's `Pick::one`. */
  function interaction(
    settings: Settings,
    profile: Profile | null,
    project: Profile | null,
  ): { readonly view: EffectiveSetting[]; readonly kept: boolean } {
    const { choices } = settings;
    const pick = (
      key: string,
      base: unknown,
      of: (profile: Profile) => unknown,
      chosen: unknown,
    ): EffectiveSetting => {
      const layers: readonly (readonly [Layer, unknown])[] = [
        ["profile", profile === null ? undefined : of(profile)],
        ["project", project === null ? undefined : of(project)],
        ["session", chosen],
      ];
      const top = layers.findLast(([, v]) => v !== undefined && v !== null);
      return top === undefined
        ? { key, value: base ?? null, layer: "settings" }
        : { key, value: top[1], layer: top[0] };
    };
    const view = [
      pick(
        "interaction.verbosity",
        settings.verbosity,
        (p) => p.interaction.verbosity,
        choices.verbosity,
      ),
      pick(
        "interaction.partOrder",
        null,
        (p) => p.interaction.partOrder,
        undefined,
      ),
      ...MODALITIES.map((modality) =>
        pick(
          `interaction.modalities.${modality}`,
          settings.modalities[modality],
          (p) => p.interaction.modalities?.[modality],
          choices[modality],
        ),
      ),
    ];
    const at = (modality: string) =>
      view.find((s) => s.key === `interaction.modalities.${modality}`);
    const kept = ["sonification", "speech", "braille"].every(
      (modality) => at(modality)?.value === false,
    );
    const keys = {
      ...Object.fromEntries(
        Object.entries(settings.keymap).map(([k, v]) => [k, [v, "settings"]]),
      ),
      ...Object.fromEntries(
        Object.entries(profile?.interaction.keymap ?? {}).map(([k, v]) => [
          k,
          [v, "profile"],
        ]),
      ),
    } as Record<string, [string, Layer]>;
    return {
      kept,
      view: [
        ...view.map((s) =>
          kept && s.key === "interaction.modalities.speech"
            ? { ...s, value: true, layer: "default" as const }
            : s,
        ),
        ...Object.entries(keys).map(([command, [value, layer]]) => ({
          key: `interaction.keymap.${command}`,
          value,
          layer,
        })),
      ],
    };
  }

  /** The sound part of the view: what the spec leaves unset, the profile fills. */
  function sound(): EffectiveSetting[] {
    const text = session.spec();
    if (text === null) return [];
    let spec: {
      readonly tracks?: readonly {
        readonly id?: string;
        readonly instrument?: string;
        readonly channels?: {
          readonly pitch?: {
            readonly field?: string;
            readonly range?: unknown;
            readonly polarity?: string;
          };
        };
      }[];
      readonly substrate?: { readonly time?: { readonly pace?: unknown } };
      readonly context?: {
        readonly ticks?: { readonly enabled?: unknown };
        readonly reference?: { readonly kind?: unknown };
      };
    };
    try {
      spec = JSON.parse(text) as typeof spec;
    } catch {
      return [];
    }
    const layers: readonly (readonly [Layer, SoundPrefs | null])[] = [
      ["profile", active()?.sound ?? null],
      ["project", own?.sound ?? null],
    ];
    const fill = (
      key: string,
      stated: unknown,
      of: (prefs: SoundPrefs) => unknown,
    ): EffectiveSetting => {
      if (stated !== undefined) return { key, value: stated, layer: "spec" };
      const top = layers
        .map(([layer, prefs]) => [layer, prefs && of(prefs)] as const)
        .findLast(([, v]) => v !== undefined && v !== null);
      return top === undefined
        ? { key, value: null, layer: "default" }
        : { key, value: top[1], layer: top[0] };
    };
    const view: EffectiveSetting[] = [];
    for (const track of spec.tracks ?? []) {
      const id = track.id ?? "";
      const pitch = track.channels?.pitch;
      if (pitch !== undefined) {
        view.push(
          fill(`sound.pitchRange.${id}`, pitch.range, (s) => s.pitchRange),
        );
      }
      view.push(fill(`sound.timbre.${id}`, track.instrument, (s) => s.timbre));
      const field = pitch?.field;
      if (field === undefined) continue;
      const stated = pitch?.polarity;
      const flips = layers.filter(([, prefs]) =>
        prefs?.polarity?.flippedFields?.includes(field),
      );
      const flipper = flips.at(-1);
      const straight = stated === "negative" ? "negative" : "positive";
      view.push({
        key: `sound.polarity.${field}`,
        value:
          flipper !== undefined
            ? straight === "positive"
              ? "negative"
              : "positive"
            : stated === undefined || stated === "auto"
              ? null
              : stated,
        layer:
          flipper !== undefined
            ? flipper[0]
            : stated === undefined || stated === "auto"
              ? "default"
              : "spec",
      });
    }
    view.push(
      fill("sound.pace", spec.substrate?.time?.pace, (s) => s.pace),
      fill(
        "sound.context.ticks",
        spec.context?.ticks?.enabled,
        (s) => s.context?.ticks,
      ),
      fill(
        "sound.context.referenceTone",
        spec.context?.reference?.kind,
        (s) => {
          const on = s.context?.referenceTone;
          return typeof on === "boolean"
            ? on
              ? "dynamic-extreme"
              : "none"
            : null;
        },
      ),
    );
    return view.filter((s) => s.layer !== "default" || s.value !== null);
  }

  /** `App::refuse_silence`: an action never turns the last output off. */
  function refuseSilence(
    settings: Settings,
    profile: Profile | null,
    project: Profile | null,
    way: keyof typeof WAYS,
  ): void {
    const now = interaction(session.settings(), active(), own);
    if (now.kept || !interaction(settings, profile, project).kept) return;
    const muted =
      now.view.find((s) => s.key === "interaction.modalities.sonification")
        ?.value === false;
    const message = `Nothing was changed: speech, sound and braille would all be off. ${
      WAYS[way === "profile" && muted ? "sound" : way]
    }`;
    session.say(message, true);
    refuse("SNR-APP-094", message);
  }

  function list(warnings: DiagnosticInfo[] = []) {
    const now = activeId();
    const info = (id: string, profile: Profile): ProfileInfo => ({
      id,
      name: profile.name,
      preset: id.startsWith("preset:"),
      active: id === now,
    });
    return {
      reply: "profiles" as const,
      profiles: [
        ...PRESETS.map(([id, profile]) => info(id, profile)),
        ...[...mine]
          .toSorted(([a], [b]) => (a < b ? -1 : 1))
          .map(([id, profile]) => info(id, profile)),
        ...(own === null ? [] : [{ ...info(PROJECT, own), active: false }]),
      ],
      warnings,
    };
  }

  function newId(name: string): string {
    const slug =
      name
        .toLowerCase()
        .split(/[^a-z0-9]+/)
        .filter((part) => part !== "")
        .join("-")
        .slice(0, 48) || "profile";
    let id = slug === PROJECT ? "profile" : slug;
    for (let n = 2; mine.has(id); n += 1) id = `${slug}-${String(n)}`;
    return id;
  }

  function check(profile: Profile): void {
    const invalid = (why: string) =>
      refuse("SNR-APP-080", `The profile is not valid: ${why}.`);
    const name = profile.name.trim();
    if (name === "" || name.length > 100) {
      invalid("the name must have 1 to 100 characters");
    }
    const hz = profile.sound.pitchRange?.hz;
    if (hz && !(hz[0] >= 20 && hz[1] <= 20_000 && hz[0] < hz[1])) {
      invalid("the pitch range must rise within 20 to 20000 Hz");
    }
    const pace = profile.sound.pace?.pointsPerSecond;
    if (pace !== undefined && !(pace > 0 && pace <= 100)) {
      invalid("the pace must be above 0 and at most 100 points per second");
    }
  }

  const activate = (id: string | null) => {
    session.setSettings({ ...session.settings(), activeProfile: id });
  };

  const handlers: MockHandlers = {
    profile_list: () => list(),
    profile_get: ({ args }) => ({
      reply: "profile" as const,
      id: args.id,
      profile: known(args.id),
    }),
    profile_activate: ({ args }) => {
      const { id } = args;
      if (id === PROJECT) known("");
      const next = id === null ? null : known(id);
      const settings = { ...session.settings(), activeProfile: id };
      refuseSilence(settings, next, own, "profile");
      activate(id);
      session.changed();
      return list();
    },
    profile_save: ({ args }) => {
      const { id, profile } = args;
      check(profile);
      if (id === PROJECT) {
        refuseSilence(session.settings(), active(), profile, "profile");
        own = profile;
      } else if (id === null) {
        mine.set(newId(profile.name), profile);
      } else {
        if (id.startsWith("preset:")) known("");
        if (id === activeId()) {
          refuseSilence(session.settings(), profile, own, "profile");
        }
        mine.set(id, profile);
      }
      session.changed();
      return list();
    },
    profile_import: ({ args }) => {
      const name = args.path.split(/[\\/]/).at(-1) ?? "";
      if (!name.toLowerCase().endsWith(".json")) {
        refuse("SNR-APP-060", `\`${name}\` is not a profile file (.json).`);
      }
      const found = files()[args.path];
      if (found === undefined) {
        refuse("SNR-APP-060", `\`${name}\` cannot be found.`);
      }
      if (typeof found === "string") {
        return refuse(
          "SNR-APP-080",
          "The profile is not valid: it is not JSON.",
        );
      }
      check(found);
      const newer = found.formatVersion !== "1.0";
      mine.set(newId(found.name), { ...found, formatVersion: "1.0" });
      return list(
        newer
          ? [
              {
                severity: "warning",
                code: "SNR-APP-082",
                rules: [],
                message: `The profile uses format version ${found.formatVersion}; preferences this version does not know were left out, and saving drops them.`,
                pointer: null,
              },
            ]
          : [],
      );
    },
    profile_export: ({ args }) => {
      const profile = known(args.id);
      if (!args.path.toLowerCase().endsWith(".json")) {
        refuse(
          "SNR-APP-021",
          "Export a profile to a .json file in an existing folder.",
        );
      }
      exported.set(args.path, profile);
      return list();
    },
    profile_flip_polarity: ({ args }) => {
      if (session.spec() === null) {
        refuse("SNR-APP-003", "There is no spec whose polarity to flip.");
      }
      const id = activeId();
      const now = active();
      const isMine = id !== null && !id.startsWith("preset:");
      const profile: Profile =
        now === null
          ? {
              format: "sonarithm-profile",
              formatVersion: "1.0",
              name: "My profile",
              sound: {},
              interaction: {},
            }
          : isMine
            ? now
            : { ...now, name: `${now.name} (mine)` };
      const target = isMine ? id : newId(profile.name);
      const fields = new Set(profile.sound.polarity?.flippedFields ?? []);
      if (!fields.delete(args.field)) fields.add(args.field);
      mine.set(target, {
        ...profile,
        sound: {
          ...profile.sound,
          polarity: {
            ...profile.sound.polarity,
            flippedFields: [...fields].toSorted(),
          },
        },
      });
      if (!isMine) activate(target);
      return session.compile();
    },
  };

  return {
    handlers,
    effective: () => [
      ...interaction(session.settings(), active(), own).view,
      ...sound(),
    ],
    refuseSilence: (settings, way) => {
      refuseSilence(settings, active(), own, way);
    },
    get: find,
    exported,
    setProject: (profile) => {
      own = profile;
    },
  };
}
