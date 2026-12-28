// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The inspector's model (B05-T02): inspector → spec → inspector loses nothing, defaults are
// the app core's, and the choices match the spec schema.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import type { EffectiveSetting } from "@sonarithm/ipc";

import type { EffectiveInput, Json } from "../src/inspector/model.ts";
import {
  MARKS,
  PITCH_SPACES,
  POLARITIES,
  REFERENCE_KINDS,
  SCALE_TYPES,
  applyPatch,
  at,
  inspectorModel,
  markPatch,
  rangeJson,
  resetPatch,
  setPatch,
} from "../src/inspector/model.ts";
import { withProfile } from "../src/inspector/profiled.ts";

/** A session spec that writes little, as an author would. */
const SESSION: Json = {
  specVersion: "0.4",
  data: {
    source: { kind: "dataset", id: "d1" },
    fields: { temp: { unit: "°C" } },
  },
  tracks: [{ id: "t", mark: "tone", channels: { pitch: { field: "temp" } } }],
};

/**
 * What the app core's defaults add, by pointer, with their rules (a stand-in for
 * `apply_defaults` in a Node test; the Rust test checks the real one).
 */
const DEFAULTS: readonly (readonly [string, Json, readonly string[]])[] = [
  ["/mode", "analysis", ["SDR-36"]],
  ["/tracks/0/channels/pitch/range", { hz: [400, 1400] }, ["SDR-08"]],
  ["/tracks/0/channels/pitch/space", "log-frequency", ["SDR-09"]],
  ["/tracks/0/channels/pitch/polarity", "auto", ["SDR-12", "SDR-13", "SDR-14"]],
  ["/tracks/0/channels/pitch/scale/type", "linear", []],
  ["/context/ticks/enabled", "auto", ["SDR-16"]],
  // These two are filled in whole, as the spec takes neither of them empty.
  ["/context/reference", { kind: "dynamic-extreme" }, ["SDR-17"]],
  ["/substrate/time/pace", { pointsPerSecond: 3 }, ["SDR-19"]],
];

function effectiveOf(session: Json): EffectiveInput {
  let spec = session;
  const defaults: { pointer: string; rules: readonly string[] }[] = [];
  for (const [path, value, rules] of DEFAULTS) {
    if (at(spec, path) === undefined) {
      spec = applyPatch(spec, setPatch(spec, path, value));
      defaults.push({ pointer: path, rules });
    }
  }
  return {
    text: JSON.stringify(spec),
    defaults,
    migrated: false,
    instruments: [
      { name: "mallet", rules: ["SDR-29"], default: true },
      { name: "sine", rules: ["SDR-29"], default: false },
    ],
  };
}

const model = (session: Json) => {
  const m = inspectorModel(effectiveOf(session), ["day", "temp"]);
  assert.ok(m !== null);
  return m;
};

test("defaults show with the app core's rules and their values", () => {
  const m = model(SESSION);
  const pitch = m.tracks[0]?.channels[0];
  assert.ok(pitch !== undefined && pitch.range !== null);
  assert.equal(pitch.name, "pitch");
  assert.deepEqual(pitch.range.value, { unit: "hz", low: 400, high: 1400 });
  assert.deepEqual(pitch.range.defaultRules, ["SDR-08"]);
  assert.equal(pitch.field.value, "temp");
  assert.equal(pitch.field.defaultRules, null);
  assert.deepEqual(m.pointsPerSecond?.defaultRules, ["SDR-19"]);
  assert.deepEqual(
    m.fields.map((f) => f.name),
    ["day", "temp"],
  );
  assert.ok(m.editable);
});

test("overriding a default adds the key, and resetting removes it again", () => {
  const range = "/tracks/0/channels/pitch/range";
  const set = applyPatch(SESSION, setPatch(SESSION, range, { hz: [300, 900] }));
  const overridden = model(set).tracks[0]?.channels[0]?.range;
  assert.ok(overridden !== undefined && overridden !== null);
  assert.deepEqual(overridden.value, { unit: "hz", low: 300, high: 900 });
  assert.equal(overridden.defaultRules, null);
  const reset = applyPatch(set, resetPatch(set, range));
  assert.deepEqual(reset, SESSION);
  assert.deepEqual(resetPatch(SESSION, range), []);
});

test("sdr_29_a_track_without_an_instrument_has_the_default_one", () => {
  const path = "/tracks/0/instrument";
  const usual = model(SESSION).tracks[0]?.instrument;
  assert.equal(usual?.value, "mallet");
  assert.deepEqual(usual.defaultRules, ["SDR-29"]);
  const set = applyPatch(SESSION, setPatch(SESSION, path, "sine"));
  const own = model(set).tracks[0]?.instrument;
  assert.equal(own?.value, "sine");
  assert.equal(own.defaultRules, null);
  assert.deepEqual(applyPatch(set, resetPatch(set, own.whole)), SESSION);
  // A profile's instrument plays where the spec names none, and only there.
  const effective: EffectiveSetting[] = [
    { key: "sound.timbre.t", value: "soft-pad", layer: "profile" },
  ];
  const profiled = withProfile(model(SESSION), effective).tracks[0]?.instrument;
  assert.equal(profiled?.value, "soft-pad");
  assert.equal(profiled.profile, "you");
  assert.equal(
    withProfile(model(set), effective).tracks[0]?.instrument.value,
    "sine",
  );
});

test("a value under parents the spec does not write is added in one operation", () => {
  const patch = setPatch(SESSION, "/context/ticks/enabled", false);
  assert.deepEqual(patch, [
    { op: "add", path: "/context", value: { ticks: { enabled: false } } },
  ]);
  assert.equal(model(applyPatch(SESSION, patch)).ticks?.value, "off");
});

/** A small seeded generator, so a failure names its seed. */
function random(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state * 1664525 + 1013904223) >>> 0;
    return state / 2 ** 32;
  };
}

/** The settings whose reset takes away more than their own value. */
const WHOLE = new Map([
  ["/context/reference/kind", "/context/reference"],
  ["/substrate/time/pace/pointsPerSecond", "/substrate/time/pace"],
]);

test("sdr_17_sdr_19_a_reset_leaves_no_empty_pace_or_reference_behind", () => {
  for (const [path, whole] of WHOLE) {
    const value = path.endsWith("kind") ? "none" : 5;
    const set = applyPatch(SESSION, setPatch(SESSION, path, value));
    const of = (m: ReturnType<typeof model>) =>
      path.endsWith("kind") ? m.reference : m.pointsPerSecond;
    const own = of(model(set));
    assert.equal(own?.value, value);
    assert.equal(own.defaultRules, null);
    assert.equal(own.whole, whole);
    // The app core refuses a spec with `"pace": {}` or `"reference": {}`.
    const reset = applyPatch(set, resetPatch(set, own.whole));
    assert.equal(at(reset, whole), undefined);
    assert.notEqual(of(model(reset))?.defaultRules, null);
  }
});

test("sdr_38_a_value_that_a_profile_fills_in_is_shown_as_the_profiles", () => {
  const effective: EffectiveSetting[] = [
    { key: "sound.pace", value: { pointsPerSecond: 2 }, layer: "profile" },
    {
      key: "sound.pitchRange.t",
      value: { hz: [300, 1200] },
      layer: "project",
    },
    { key: "sound.context.ticks", value: false, layer: "profile" },
    { key: "sound.context.referenceTone", value: "none", layer: "profile" },
  ];
  const shown = withProfile(model(SESSION), effective);
  const range = shown.tracks[0]?.channels[0]?.range;
  assert.ok(range !== undefined && range !== null);
  assert.deepEqual(range.value, { unit: "hz", low: 300, high: 1200 });
  assert.equal(range.profile, "project");
  for (const [setting, value] of [
    [shown.pointsPerSecond, 2],
    [shown.ticks, "off"],
    [shown.reference, "none"],
  ] as const) {
    assert.equal(setting?.value, value);
    assert.equal(setting.profile, "you");
  }
  // What the spec writes wins, and is not called the profile's.
  const path = "/substrate/time/pace/pointsPerSecond";
  const own = withProfile(
    model(applyPatch(SESSION, setPatch(SESSION, path, 5))),
    effective,
  ).pointsPerSecond;
  assert.equal(own?.value, 5);
  assert.equal(own.profile, undefined);
  // Without a profile it is the default.
  const none = withProfile(model(SESSION), [
    { key: "sound.pace", value: null, layer: "default" },
  ]).pointsPerSecond;
  assert.equal(none?.value, 3);
  assert.equal(none.profile, undefined);
  assert.deepEqual(none.defaultRules, ["SDR-19"]);
});

test("b05_t02 inspector to spec to inspector loses nothing (property)", () => {
  for (let seed = 1; seed <= 200; seed += 1) {
    const next = random(seed);
    const pick = <T>(list: readonly T[]): T =>
      list[Math.floor(next() * list.length)] as T;
    let session: Json = SESSION;
    const expected = new Map<string, unknown>();
    for (let step = 0; step < 6; step += 1) {
      const low = Math.round(20 + next() * 2000);
      const edits: readonly (readonly [string, Json, unknown])[] = [
        [
          "/tracks/0/channels/pitch/range",
          rangeJson({ unit: "hz", low, high: low + 100 }),
          { unit: "hz", low, high: low + 100 },
        ],
        ["/tracks/0/channels/pitch/polarity", pick(POLARITIES), undefined],
        ["/tracks/0/channels/pitch/space", pick(PITCH_SPACES), undefined],
        ["/tracks/0/channels/pitch/scale/type", pick(SCALE_TYPES), undefined],
        ["/tracks/0/mark", pick(MARKS), undefined],
        ["/context/reference/kind", pick(REFERENCE_KINDS), undefined],
        [
          "/substrate/time/pace/pointsPerSecond",
          Math.round(next() * 80) / 10 + 0.5,
          undefined,
        ],
        [
          "/data/fields/temp/concept",
          pick(["temperature", "price", "size"]),
          undefined,
        ],
      ];
      const [path, value, shown] = pick(edits);
      if (next() < 0.25) {
        const whole = WHOLE.get(path) ?? path;
        session = applyPatch(session, resetPatch(session, whole));
        expected.delete(path);
      } else {
        session = applyPatch(session, setPatch(session, path, value));
        expected.set(path, shown ?? value);
      }
    }
    const m = model(session);
    const settings = [
      m.tracks[0]?.channels[0]?.range,
      m.tracks[0]?.channels[0]?.polarity,
      m.tracks[0]?.channels[0]?.space,
      m.tracks[0]?.channels[0]?.scaleType,
      m.tracks[0]?.mark,
      m.reference,
      m.pointsPerSecond,
      m.fields.find((f) => f.name === "temp")?.concept,
    ];
    for (const setting of settings) {
      assert.ok(
        setting !== undefined && setting !== null,
        `seed ${String(seed)}`,
      );
      if (expected.has(setting.pointer)) {
        assert.deepEqual(
          setting.value,
          expected.get(setting.pointer),
          `seed ${String(seed)} ${setting.pointer}`,
        );
        assert.equal(
          setting.defaultRules,
          null,
          `seed ${String(seed)} ${setting.pointer}`,
        );
      } else if (
        setting.pointer !== "/data/fields/temp/concept" &&
        setting.pointer !== "/tracks/0/mark"
      ) {
        assert.ok(
          setting.defaultRules !== null,
          `seed ${String(seed)} ${setting.pointer} is a default`,
        );
      }
    }
  }
});

test("a spec migrated in memory is shown but not edited", () => {
  const m = inspectorModel({ ...effectiveOf(SESSION), migrated: true }, []);
  assert.equal(m?.editable, false);
  assert.equal(
    inspectorModel(
      { text: null, defaults: [], migrated: false, instruments: [] },
      [],
    ),
    null,
  );
});

const schema = JSON.parse(
  readFileSync(
    new URL("../../../schemas/sonarithm-spec-0.4.schema.json", import.meta.url),
    "utf8",
  ),
) as {
  $defs: Record<string, { enum?: string[]; oneOf?: { const?: string }[] }>;
};
const choices = (name: string) => {
  const def = schema.$defs[name];
  return def?.enum ?? def?.oneOf?.map((alt) => alt.const) ?? [];
};

test("the inspector's choices are the spec schema's", () => {
  assert.deepEqual([...MARKS], choices("Mark"));
  assert.deepEqual([...POLARITIES], choices("Polarity"));
  assert.deepEqual([...SCALE_TYPES], choices("ScaleType"));
  assert.deepEqual([...PITCH_SPACES], choices("PitchSpace"));
  assert.deepEqual([...REFERENCE_KINDS], choices("ReferenceKind"));
});

test("f_324_a_new_mark_removes_what_it_does_not_take_in_one_patch", () => {
  const session: Json = {
    tracks: [
      { id: "a", mark: "tone", channels: { pitch: { field: "y" }, pan: {} } },
      {
        id: "b",
        mark: "glide",
        channels: { pitch: { field: "y" }, loudness: { value: { db: -20 } } },
      },
      { id: "c", mark: "audify", audify: { k: 400 } },
    ],
  };
  const all = markPatch(session, 0, "audify");
  assert.deepEqual(all.removed, { channels: ["pitch", "pan"], audify: false });
  assert.deepEqual(at(applyPatch(session, all.patch), "/tracks/0"), {
    id: "a",
    mark: "audify",
  });
  // An audification takes a loudness, so that stays.
  const some = markPatch(session, 1, "audify");
  assert.deepEqual(some.removed.channels, ["pitch"]);
  assert.deepEqual(at(applyPatch(session, some.patch), "/tracks/1"), {
    id: "b",
    mark: "audify",
    channels: { loudness: { value: { db: -20 } } },
  });
  // The way back: no other mark takes a speed-up.
  const back = markPatch(session, 2, "tone");
  assert.deepEqual(back.removed, { channels: [], audify: true });
  assert.deepEqual(at(applyPatch(session, back.patch), "/tracks/2"), {
    id: "c",
    mark: "tone",
  });
  // Between two marks of notes nothing goes.
  assert.deepEqual(markPatch(session, 0, "glide").patch, [
    { op: "add", path: "/tracks/0/mark", value: "glide" },
  ]);
});
