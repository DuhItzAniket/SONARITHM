// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Profiles by keyboard (B05-T10; ADR-0020, SDR-15, SDR-38, A11Y-12): choosing, a copy of
// one's own, its settings, the flip that a profile keeps, import and export. The mock host
// has the app core's own presets and its rules (`src/e2e/mock-profiles.ts`).

import type { Profile } from "@sonarithm/ipc";
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

interface Mock {
  profile(id: string): Profile | null;
  commands(): string[];
}

const TWO = JSON.stringify({
  specVersion: "0.1",
  data: { source: { kind: "dataset", id: "d1" } },
  tracks: [
    {
      id: "temp",
      mark: "tone",
      channels: { pitch: { field: "temperature", polarity: "positive" } },
    },
  ],
});

/** Starts with these window values set, and keeps every text that a live region holds. */
async function start(page: Page, set: Readonly<Record<string, unknown>> = {}) {
  await page.addInitScript(
    (values) => {
      for (const [name, value] of Object.entries(values)) {
        Reflect.set(window, `__SONARITHM_MOCK_${name}__`, value);
      }
      const said: string[] = [];
      Reflect.set(window, "__SAID__", said);
      new MutationObserver((changes) => {
        const regions = new Set(
          changes.map((change) =>
            (change.target instanceof Element
              ? change.target
              : change.target.parentElement
            )?.closest("[data-announcer] [aria-live]"),
          ),
        );
        for (const region of regions) {
          const text = region?.textContent ?? "";
          if (text !== "") said.push(text);
        }
      }).observe(document, { childList: true, subtree: true });
    },
    { DATASET: { rows: 50 }, COMPILED: true, SPEC: TWO, ...set },
  );
  await page.goto("/e2e.html");
  await expect(explorer(page)).toBeVisible();
}

const explorer = (page: Page) =>
  page.getByRole("application", { name: /^Chart explorer/ });
const spoken = (page: Page) =>
  page.evaluate(() => (Reflect.get(window, "__SAID__") as string[]).join("\n"));
const times = async (page: Page, text: string) =>
  (await spoken(page)).split(text).length - 1;
/** `text` is said, and once: also not again a little later. */
async function saidOnce(page: Page, text: string): Promise<void> {
  await expect.poll(() => times(page, text), text).toBe(1);
  await page.waitForTimeout(300);
  expect(await times(page, text), text).toBe(1);
}
/** What the mock host has of the profile `id`. */
const held = (page: Page, id: string) =>
  page.evaluate(
    (which) =>
      (Reflect.get(window, "__SONARITHM_MOCK__") as Mock).profile(which),
    id,
  );
const commands = (page: Page) =>
  page.evaluate(() =>
    (Reflect.get(window, "__SONARITHM_MOCK__") as Mock).commands(),
  );
const compiles = async (page: Page) =>
  (await commands(page)).filter((c) => c === "compile").length;

async function run(page: Page, command: string): Promise<void> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(command);
  await page.keyboard.press("Enter");
}

const dialog = (page: Page) => page.getByRole("dialog", { name: "Profiles" });
const chooser = (page: Page) =>
  dialog(page).getByRole("button", { name: /Profile$/ });
const setting = (page: Page, name: RegExp) =>
  dialog(page).getByRole("button", { name });

/** Opens the select `trigger` and chooses `name` with the keyboard. */
async function choose(page: Page, trigger: Locator, name: string | RegExp) {
  await trigger.focus();
  await page.keyboard.press("Enter");
  const option = page.getByRole("option", { name });
  await expect(option).toBeVisible();
  for (let i = 0; i < 12; i += 1) {
    if (await option.evaluate((e) => e === document.activeElement)) break;
    await page.keyboard.press(i === 0 ? "Home" : "ArrowDown");
  }
  await expect(option).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(option).toHaveCount(0);
}

async function openProfiles(page: Page): Promise<void> {
  await run(page, "Profiles");
  await expect(dialog(page)).toBeVisible();
  await expect(chooser(page)).toBeFocused();
}

/** Makes "My profile" and uses it. */
async function own(page: Page): Promise<void> {
  await openProfiles(page);
  await dialog(page).getByRole("button", { name: "Make my own copy" }).focus();
  await page.keyboard.press("Enter");
  await expect(
    dialog(page).getByRole("textbox", { name: "Name" }),
  ).toBeFocused();
}

test("sdr_38_a_preset_is_chosen_and_said_once_with_the_speech_it_turns_off", async ({
  page,
}) => {
  await start(page);
  await openProfiles(page);
  const before = await compiles(page);
  await choose(page, chooser(page), /^BLV chart reading/);
  await saidOnce(page, "“BLV chart reading” is in use.");
  await expect(dialog(page)).toContainText("Instrument: Square");
  await expect(dialog(page)).toContainText("Rate: 3 points per second");
  // The sound follows, with one compile.
  await expect.poll(() => compiles(page)).toBe(before + 1);
  // The option says that speech goes off before Enter does it.
  await chooser(page).focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("option", { name: "Analyst (preset)" }),
  ).toHaveAccessibleDescription("Turns speech off");
  await page.keyboard.press("Escape");
  await choose(page, chooser(page), /^Analyst/);
  await saidOnce(page, "“Analyst” is in use. Speech off.");
  await expect(dialog(page)).toContainText("This profile turns speech off");
  await choose(page, chooser(page), "None");
  await saidOnce(page, "No profile is in use. Speech on.");
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
});

test("a11y_10_a_preset_that_would_silence_the_app_is_refused_and_says_the_way_out", async ({
  page,
}) => {
  await start(page);
  await explorer(page).focus();
  await page.keyboard.press("s");
  await expect.poll(() => times(page, "Sonification off")).toBe(1);
  await openProfiles(page);
  await choose(page, chooser(page), /^Analyst/);
  const refused =
    "Nothing was changed: speech, sound and braille would all be off. Turn the sound on first.";
  await saidOnce(page, refused);
  await expect(dialog(page)).toContainText(refused);
  await expect(chooser(page)).toContainText("None");
});

test("the_listeners_own_toggle_holds_until_they_use_the_profiles_choices", async ({
  page,
}) => {
  await start(page);
  // Off and on again: an explicit choice, above every profile.
  await explorer(page).focus();
  await page.keyboard.press("t");
  await page.keyboard.press("t");
  await openProfiles(page);
  await choose(page, chooser(page), /^Analyst/);
  await saidOnce(page, "“Analyst” is in use.");
  expect(await spoken(page)).not.toContain("“Analyst” is in use. Speech off.");
  await expect(dialog(page)).toContainText(
    "Speech: off. Not in effect: you chose on yourself.",
  );
  await dialog(page)
    .getByRole("button", { name: "Use the profile's choices" })
    .press("Enter");
  await expect(dialog(page)).not.toContainText("Not in effect");
});

test("a_copy_is_made_with_the_focus_on_its_name", async ({ page }) => {
  await start(page);
  await openProfiles(page);
  await choose(page, chooser(page), /^Classroom/);
  await dialog(page)
    .getByRole("button", { name: "Make my own copy" })
    .press("Enter");
  const name = dialog(page).getByRole("textbox", { name: "Name" });
  await expect(name).toBeFocused();
  await expect(name).toHaveValue("Classroom (mine)");
  await saidOnce(page, "“Classroom (mine)” is made and in use.");
  await name.fill("Class 7");
  await page.keyboard.press("Tab");
  await saidOnce(page, "The profile is now called “Class 7”.");
  await expect(chooser(page)).toContainText("Class 7");
  // The preset is as it was.
  expect((await held(page, "preset:classroom"))?.name).toBe("Classroom");
});

test("sdr_38_instrument_marks_range_and_rate_are_set_and_said_once", async ({
  page,
}) => {
  await start(page);
  await own(page);
  await choose(page, setting(page, /Instrument$/), "Square");
  await saidOnce(page, "Instrument: Square. Saved in “My profile”.");
  await choose(page, setting(page, /Marks$/), "One continuous sound");
  await saidOnce(page, "Marks: One continuous sound. Saved in “My profile”.");
  await dialog(page)
    .getByRole("switch", { name: "My own pitch range" })
    .press("Space");
  await saidOnce(
    page,
    "Pitch range: 400 Hz to 1,400 Hz. Saved in “My profile”.",
  );
  const low = dialog(page).getByRole("spinbutton", { name: "Lowest pitch" });
  await low.fill("300");
  await page.keyboard.press("Enter");
  await saidOnce(
    page,
    "Pitch range: 300 Hz to 1,400 Hz. Saved in “My profile”.",
  );
  await dialog(page)
    .getByRole("switch", { name: "My own rate" })
    .press("Space");
  await saidOnce(page, "Rate: 3 points per second. Saved in “My profile”.");
  const rate = dialog(page).getByRole("spinbutton", {
    name: "Points per second",
  });
  await rate.fill("2.5");
  await page.keyboard.press("Enter");
  await saidOnce(page, "Rate: 2.5 points per second. Saved in “My profile”.");
  expect((await held(page, "my-profile"))?.sound).toEqual({
    timbre: "square",
    marks: "continuous",
    pitchRange: { hz: [300, 1400] },
    pace: { pointsPerSecond: 2.5 },
  });
  // Kept as typed, and a value beyond the limits says which one is kept instead.
  await rate.fill("0.0005");
  await page.keyboard.press("Enter");
  await saidOnce(
    page,
    "Set to 0.01 points per second, the nearest allowed value. Rate: 0.01 points per second. Saved in “My profile”.",
  );
  await low.fill("300.12345");
  await page.keyboard.press("Enter");
  await saidOnce(page, "Pitch range: 300.12345 Hz to 1,400 Hz.");
  await expect(low).toHaveValue("300.12345 Hz");
  // And taken away again.
  await dialog(page)
    .getByRole("switch", { name: "My own rate" })
    .press("Space");
  await saidOnce(page, "Rate: As the spec has it. Saved in “My profile”.");
  expect(await seriousViolations(page)).toEqual([]);
});

test("sdr_38_the_inspector_says_that_the_rate_is_the_profiles", async ({
  page,
}) => {
  await start(page);
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  await inspector.getByRole("button", { name: /^Context cues/ }).press("Enter");
  const pace = inspector.getByRole("spinbutton", { name: "Pace" });
  await expect(pace).toHaveAccessibleDescription(/Default \(SDR-19\)\.$/);
  await own(page);
  await dialog(page)
    .getByRole("switch", { name: "My own rate" })
    .press("Space");
  const rate = dialog(page).getByRole("spinbutton", {
    name: "Points per second",
  });
  await rate.fill("2");
  await page.keyboard.press("Enter");
  await saidOnce(page, "Rate: 2 points per second. Saved in “My profile”.");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  // What sounds, and whose it is; the spec has no rate, so there is nothing to reset.
  await expect(pace).toHaveAttribute("aria-valuenow", "2");
  await expect(pace).toHaveAccessibleDescription(/From your profile\.$/);
  await expect(pace).not.toHaveAccessibleDescription(/Default/);
  const reset = inspector.getByRole("button", {
    name: "Reset Pace to default",
  });
  await expect(reset).toHaveCount(0);
  // A change here is the spec's, which wins.
  await pace.focus();
  await page.keyboard.press("ArrowUp");
  await expect(pace).toHaveAttribute("aria-valuenow", "2.5");
  await expect(pace).not.toHaveAccessibleDescription(/profile/);
  await expect(reset).toBeVisible();
});

test("a11y_12_the_order_of_what_is_said_is_changed_and_the_focus_stays", async ({
  page,
}) => {
  await start(page);
  await own(page);
  const list = dialog(page).getByRole("grid", {
    name: "Order in short announcements",
  });
  const down = list.getByRole("button", { name: "Move Value down" });
  // As a listener reaches it: the row, then along it past the handle and "Move up".
  await list.getByRole("row", { name: "Level" }).focus();
  await page.keyboard.press("ArrowDown");
  for (let i = 0; i < 3; i += 1) await page.keyboard.press("ArrowRight");
  await expect(down).toBeFocused();
  await page.keyboard.press("Enter");
  await saidOnce(page, "Value is now 3 of 5. Saved in “My profile”.");
  await expect(down).toBeFocused();
  await expect
    .poll(
      async () =>
        (await held(page, "my-profile"))?.interaction.partOrder?.terse,
    )
    .toEqual(["level", "x", "value", "tags", "provenance"]);
  // At the end there is no further down: the focus does not fall out of the list.
  await page.keyboard.press("Enter");
  await saidOnce(page, "Value is now 4 of 5.");
  await page.keyboard.press("Enter");
  await saidOnce(page, "Value is now 5 of 5.");
  await expect(
    list.getByRole("button", { name: "Move Value up" }),
  ).toBeFocused();
  await dialog(page)
    .getByRole("button", { name: "Use the usual order" })
    .press("Enter");
  await expect
    .poll(async () => (await held(page, "my-profile"))?.interaction.partOrder)
    .toBeUndefined();
});

/** Opens the Inspector's "Mapping" and returns the switch for "temperature". */
async function flipSwitch(page: Page): Promise<Locator> {
  await page
    .getByRole("complementary", { name: "Inspector" })
    .getByRole("button", { name: /^Mapping/ })
    .press("Enter");
  return page.getByRole("switch", { name: "Always flip “temperature” for me" });
}

test("sdr_15_the_switch_beside_the_inspectors_choice_flips_in_the_profile", async ({
  page,
}) => {
  await start(page);
  const flip = await flipSwitch(page);
  await expect(flip).toHaveAccessibleDescription(
    "For every field named “temperature”, in every project. Kept in your profile.",
  );
  await flip.press("Space");
  await saidOnce(
    page,
    "“temperature” is flipped: higher values sound lower. This is kept in the new profile “My profile”, which is now in use, for every field named “temperature”.",
  );
  await expect(flip).toBeChecked();
  await expect(flip).toBeFocused();
  // The sentence under the choice says what sounds, not only what the spec has.
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  await expect(inspector).toContainText(
    "Higher values sound lower. The spec says higher, and your profile flips “temperature”.",
  );
  // The spec is unchanged, so there is nothing to undo.
  expect(
    (await commands(page)).filter((c) => c.startsWith("spec_apply")),
  ).toEqual([]);
  await flip.press("Space");
  await saidOnce(
    page,
    "“temperature” is no longer flipped. Saved in “My profile”.",
  );
  await expect(flip).not.toBeChecked();
});

test("sdr_15_p_in_the_explorer_flips_and_p_again_flips_back", async ({
  page,
}) => {
  await start(page, {});
  await openProfiles(page);
  await choose(page, chooser(page), /^BLV/);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await explorer(page).focus();
  await page.keyboard.press("p");
  // A preset is never changed: the copy and the flip are said together.
  await saidOnce(
    page,
    "This is kept in the new profile “BLV chart reading (mine)”, which is now in use",
  );
  await page.keyboard.press("p");
  await saidOnce(page, "“temperature” is no longer flipped.");
});

test("sdr_15_a_projects_flip_is_named_and_the_switch_cannot_undo_it", async ({
  page,
}) => {
  await start(page, {
    PROJECT_PROFILE: {
      format: "sonarithm-profile",
      formatVersion: "1.0",
      name: "Study",
      sound: { polarity: { flippedFields: ["temperature"] } },
      interaction: {},
    },
  });
  const flip = await flipSwitch(page);
  await expect(flip).not.toBeChecked();
  await expect(flip).toHaveAccessibleDescription(
    /This project flips “temperature”\. This switch cannot turn that off\./,
  );
  await expect(
    page.getByRole("complementary", { name: "Inspector" }),
  ).toContainText("and this project flips “temperature”.");
});

test("a_profile_is_imported_but_not_used_and_exported_by_name", async ({
  page,
}) => {
  await start(page, {
    OPEN_PATH: "C:\\Users\\someone\\class-7.json",
    PROFILE_FILES: {
      "C:\\Users\\someone\\class-7.json": {
        format: "sonarithm-profile",
        formatVersion: "1.4",
        name: "Class 7",
        sound: { timbre: "sine" },
        interaction: { modalities: { speech: false } },
      },
    },
    SAVE: "C:\\Users\\someone\\mine.json",
  });
  await own(page);
  await dialog(page).getByRole("button", { name: "Import…" }).press("Enter");
  await saidOnce(
    page,
    "“Class 7” is imported. Choose it under Profile to use it.",
  );
  // What a newer file loses is said with it.
  expect(await spoken(page)).toContain("were left out");
  await expect(chooser(page)).toContainText("My profile");
  await dialog(page).getByRole("button", { name: "Export…" }).press("Enter");
  await saidOnce(page, "“My profile” is exported to mine.json.");
  // The folder is nowhere (rule 9).
  expect(await spoken(page)).not.toContain("someone");
  await expect(page.locator("body")).not.toContainText("someone");
  await expect(
    dialog(page).getByRole("button", { name: "Export…" }),
  ).toBeFocused();
});

test("a_cancelled_dialog_changes_nothing_and_a_bad_file_is_refused_in_words", async ({
  page,
}) => {
  await start(page, { PROFILE_FILES: { "C:\\x\\bad.json": "no profile" } });
  await openProfiles(page);
  const button = dialog(page).getByRole("button", { name: "Import…" });
  await button.press("Enter");
  await page.waitForTimeout(300);
  expect(await commands(page)).not.toContain("profile_import");
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_OPEN_PATH__", "C:\\x\\bad.json");
  });
  await button.press("Enter");
  await saidOnce(
    page,
    "Nothing was changed. The profile is not valid: it is not JSON.",
  );
  await expect(dialog(page)).toContainText("it is not JSON");
});

test("profiles_open_from_preferences_and_give_the_focus_back", async ({
  page,
}) => {
  await start(page);
  await run(page, "Preferences");
  const preferences = page.getByRole("dialog", { name: "Preferences" });
  const button = preferences.getByRole("button", { name: "Profiles…" });
  await expect(button).toHaveAccessibleDescription("No profile is in use.");
  await button.press("Enter");
  await expect(chooser(page)).toBeFocused();
  await choose(page, chooser(page), /^Classroom/);
  await saidOnce(page, "“Classroom” is in use.");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await expect(button).toBeFocused();
  await expect(button).toHaveAccessibleDescription("Profile: Classroom");
});
