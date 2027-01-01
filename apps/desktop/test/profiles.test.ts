// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The profiles' own logic (B05-T10): what a profile sets, in words, and the flip (SDR-15).
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { SOURCE_LOCALE, createLocalizer } from "@sonarithm/i18n";
import type { CursorState, EffectiveSetting, Profile } from "@sonarithm/ipc";

import {
  emptyProfile,
  linesOf,
  sameSound,
  withOrder,
  withSound,
  withoutFlip,
} from "../src/profiles/model.ts";
import type { InUse } from "../src/profiles/polarity.ts";
import {
  effectText,
  flipSpeech,
  flipTarget,
  polarityOf,
} from "../src/profiles/polarity.ts";
import { fileNameOf } from "../src/profiles/fileName.ts";

const locales = new URL(
  "../../../crates/sonarithm-i18n/locales/en-US/",
  import.meta.url,
);
const t = createLocalizer(
  SOURCE_LOCALE,
  readdirSync(locales)
    .filter((name) => name.endsWith(".ftl"))
    .map((name) => readFileSync(new URL(name, locales), "utf8")),
);

const mine: Profile = {
  ...emptyProfile("Mine"),
  sound: {
    timbre: "square",
    pitchRange: { hz: [300, 900] },
    polarity: { concepts: { cost: "negative" }, flippedFields: ["temp"] },
    context: { referenceTone: true },
  },
  interaction: { modalities: { speech: false }, verbosity: "verbose" },
};

test("sdr_38_what_a_profile_sets_is_said_in_words", () => {
  assert.deepEqual(
    linesOf(t, mine, []).map(({ text }) => text),
    [
      "Instrument: Square",
      "Pitch range: 300 Hz to 900 Hz",
      "Reference tone: on",
      "Values of the concept cost: higher values sound lower",
      "Always flipped: temp",
      "Speech: off",
      "Announcements: long",
    ],
  );
});

test("a_line_says_what_holds_instead", () => {
  const effective: EffectiveSetting[] = [
    { key: "interaction.modalities.speech", value: true, layer: "session" },
    { key: "interaction.verbosity", value: "terse", layer: "project" },
    { key: "sound.timbre.temp", value: "sine", layer: "spec" },
    // The spec writes the tone in its own way: the same as the profile's.
    {
      key: "sound.context.referenceTone",
      value: "dynamic-extreme",
      layer: "project",
    },
  ];
  const lines = linesOf(t, mine, effective);
  const text = (key: string) => lines.find((line) => line.key === key)?.text;
  assert.equal(
    text("interaction.modalities.speech"),
    "Speech: off. Not in effect: you chose on yourself.",
  );
  assert.equal(
    text("interaction.verbosity"),
    "Announcements: long. Not in effect: this project sets short.",
  );
  assert.equal(
    text("sound.timbre"),
    "Instrument: Square. Not in effect: the project's spec sets its own.",
  );
  assert.equal(text("sound.context.referenceTone"), "Reference tone: on");
  assert.deepEqual(
    lines.filter(({ byYou }) => byYou).map(({ key }) => key),
    ["interaction.modalities.speech"],
  );
});

test("a_value_that_is_taken_away_leaves_nothing_behind", () => {
  assert.deepEqual(withSound(mine, { timbre: null }).sound.timbre, undefined);
  assert.equal("timbre" in withSound(mine, { timbre: null }).sound, false);
  assert.deepEqual(withoutFlip(mine, "temp").sound.polarity, {
    concepts: { cost: "negative" },
  });
  const flipped = withSound(emptyProfile("x"), {
    polarity: { flippedFields: ["a"] },
  });
  assert.equal("polarity" in withoutFlip(flipped, "a").sound, false);
  const order = { terse: ["value" as const], verbose: ["value" as const] };
  assert.equal(
    "partOrder" in withOrder(withOrder(mine, order), null).interaction,
    false,
  );
});

test("only_a_change_of_the_sound_needs_a_compile", () => {
  assert.equal(sameSound(null, emptyProfile("Empty")), true);
  assert.equal(sameSound(mine, { ...mine, name: "Other" }), true);
  assert.equal(sameSound(mine, withSound(mine, { timbre: "sine" })), false);
});

const inUse = (
  profile: Profile | null,
  value: unknown,
  layer: EffectiveSetting["layer"],
): InUse => ({
  info:
    profile === null
      ? null
      : { id: profile.name, name: profile.name, preset: false, active: true },
  profile,
  effective: [{ key: "sound.polarity.temp", value, layer }],
});

test("sdr_15_the_text_says_what_sounds_and_who_decides", () => {
  const byMe = polarityOf(inUse(mine, "negative", "profile"), "temp");
  assert.equal(byMe.flipped, true);
  assert.equal(
    effectText(t, "temp", "positive", byMe),
    "Higher values sound lower. The spec says higher, and your profile flips “temp”.",
  );
  const byProject = polarityOf(
    inUse(emptyProfile("Mine"), "positive", "project"),
    "temp",
  );
  assert.equal(byProject.flipped, false);
  assert.equal(
    effectText(t, "temp", "negative", byProject),
    "Higher values sound higher. The spec says lower, and this project flips “temp”.",
  );
  const spec = polarityOf(inUse(null, "negative", "spec"), "temp");
  assert.equal(effectText(t, "temp", "negative", spec), null);
});

test("sdr_15_the_first_flip_says_both_facts_in_one_sentence", () => {
  const before = inUse(null, null, "default");
  const after = inUse(mine, "negative", "profile");
  assert.equal(
    flipSpeech(t, "temp", before, after),
    "“temp” is flipped: higher values sound lower. This is kept in the new profile “Mine”, which is now in use, for every field named “temp”.",
  );
  assert.equal(
    flipSpeech(t, "temp", after, after),
    "“temp” is flipped: higher values sound lower. Kept in “Mine” for every field named “temp”.",
  );
  const back = inUse(withoutFlip(mine, "temp"), null, "default");
  assert.equal(
    flipSpeech(t, "temp", after, back),
    "“temp” is no longer flipped. Saved in “Mine”.",
  );
});

test("sdr_15_p_flips_the_series_of_the_cursor", () => {
  const track = (id: string, field: string) => ({
    id,
    channels: { pitch: { field } },
  });
  const spec = (...tracks: unknown[]) => JSON.stringify({ tracks });
  const at = (label: string) =>
    ({ path: [{ level: "series", label }] }) as unknown as CursorState;
  assert.deepEqual(flipTarget(null, null), { none: "nothing" });
  assert.deepEqual(flipTarget(spec({ id: "a", channels: {} }), null), {
    none: "nothing",
  });
  assert.deepEqual(flipTarget(spec(track("a", "temp")), null), {
    field: "temp",
  });
  const two = spec(track("a", "temp"), track("b", "rain"));
  assert.deepEqual(flipTarget(two, null), { none: "which" });
  assert.deepEqual(flipTarget(two, at("rain")), { field: "rain" });
  assert.deepEqual(flipTarget(two, at("elsewhere")), { none: "which" });
});

test("an_export_suggests_a_file_name_that_every_system_takes", () => {
  assert.equal(
    fileNameOf("BLV chart reading (mine)"),
    "BLV-chart-reading-(mine).json",
  );
  assert.equal(fileNameOf('a/b\\c:"d"'), "a-b-c-d.json");
  assert.equal(fileNameOf("..."), "profile.json");
});
