// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The inspector (B05-T02; keyboard-and-navigation §5.8; A11Y-29, SDR-15, FR-113; T-08).
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

/** A spec that writes the pitch field and nothing else of the mapping. */
const SPEC = JSON.stringify(
  {
    specVersion: "0.4",
    data: {
      source: { kind: "dataset", id: "mock-1" },
      fields: { temperature: { concept: "temperature" } },
    },
    tracks: [
      {
        id: "temperature",
        mark: "tone",
        channels: { pitch: { field: "temperature" } },
      },
    ],
  },
  null,
  2,
);

interface Mock {
  specText(): string | null;
}

const host = (page: Page) =>
  page.evaluateHandle(() => Reflect.get(window, "__SONARITHM_MOCK__") as Mock);
const spec = async (page: Page): Promise<Record<string, unknown>> =>
  JSON.parse(
    (await (await host(page)).evaluate((m) => m.specText())) ?? "{}",
  ) as Record<string, unknown>;
const pitch = async (page: Page) => {
  const s = (await spec(page)) as {
    tracks: { channels: { pitch: Record<string, unknown> } }[];
  };
  return s.tracks[0]?.channels.pitch;
};
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const inspector = (page: Page) =>
  page.getByRole("complementary", { name: "Inspector" });

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/** Opens the Mapping section by keyboard. */
async function openMapping(page: Page) {
  const header = inspector(page).getByRole("button", {
    name: "Mapping, NUMISONA",
  });
  await header.focus();
  await expect(header).toHaveAttribute("aria-expanded", "false");
  await page.keyboard.press("Enter");
  await expect(header).toHaveAttribute("aria-expanded", "true");
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript((text) => {
    Reflect.set(window, "__SONARITHM_MOCK_SPEC__", text);
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 100 });
  }, SPEC);
  await page.goto("/e2e.html");
  await expect(
    inspector(page).getByRole("button", { name: "Mapping, NUMISONA" }),
  ).toBeVisible();
});

test("t_08_flip_polarity_and_change_the_pitch_range_by_keyboard", async ({
  page,
}) => {
  const mod = await primary(page);
  await openMapping(page);

  // The range is the compiler's default, said with its unit, limits and rule.
  const high = inspector(page).getByRole("spinbutton", {
    name: "Pitch range high",
  });
  await expect(high).toHaveValue("1,400 Hz");
  await expect(high).toHaveAttribute("aria-valuetext", "1,400 hertz");
  await expect(high).toHaveAttribute("aria-valuemin", "20");
  await expect(high).toHaveAttribute("aria-valuemax", "20000");
  await expect(high).toHaveAccessibleDescription(
    "20 Hz to 20,000 Hz. Default (SDR-08).",
  );

  // Polarity: arrows move between the choices, Space picks one; the effect is said in words.
  const automatic = inspector(page).getByRole("radio", { name: "Automatic" });
  await expect(automatic).toBeChecked();
  await expect(
    inspector(page).getByText(
      "Automatic, from the field's concept: higher values sound higher. Default (SDR-12, SDR-13, SDR-14).",
    ),
  ).toBeVisible();
  await automatic.focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Space");
  const negative = inspector(page).getByRole("radio", { name: "Negative" });
  await expect(negative).toBeChecked();
  await expect.poll(async () => (await pitch(page))?.polarity).toBe("negative");
  await expect(
    inspector(page).getByText("Polarity negative: higher values sound lower."),
  ).toBeVisible();

  // The range's high end, typed with its unit and an SI prefix.
  await high.focus();
  // Select the field's text with keys every platform shares.
  await page.keyboard.press("End");
  await page.keyboard.press("Shift+Home");
  await page.keyboard.type("1.2 kHz");
  await page.keyboard.press("Enter");
  await expect
    .poll(async () => (await pitch(page))?.range)
    .toEqual({ hz: [400, 1200] });
  await expect(high).toHaveValue("1,200 Hz");
  await expect(high).toHaveAttribute("aria-valuetext", "1,200 hertz");
  await expect(high).toHaveAccessibleDescription("20 Hz to 20,000 Hz.");
  // Primary+Z in the field itself is the field's own undo, not the spec's.
  expect((await pitch(page))?.range).toEqual({ hz: [400, 1200] });

  // A typed value below the channel's limit is kept as the lowest allowed one, and said.
  const low = inspector(page).getByRole("spinbutton", {
    name: "Pitch range low",
  });
  await low.focus();
  await page.keyboard.press("End");
  await page.keyboard.press("Shift+Home");
  await page.keyboard.type("5 Hz");
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText(
    "Set to 20 hertz, the nearest allowed value.",
  );
  await expect(low).toHaveAttribute("aria-valuenow", "20");
  await expect
    .poll(async () => (await pitch(page))?.range)
    .toEqual({ hz: [20, 1200] });
  // Undone from outside the field (in it, Primary+Z is the field's own undo).
  await negative.focus();
  await page.keyboard.press(`${mod}+z`);
  await expect(polite(page)).toHaveText("Undid spec change: Set Pitch range");
  expect((await pitch(page))?.range).toEqual({ hz: [400, 1200] });

  // Undo, outside a text field, restores the default and names the edit.
  await negative.focus();
  await page.keyboard.press(`${mod}+z`);
  await expect(polite(page)).toHaveText("Undid spec change: Set Pitch range");
  await expect(high).toHaveValue("1,400 Hz");
  await expect(high).toHaveAccessibleDescription(
    "20 Hz to 20,000 Hz. Default (SDR-08).",
  );

  // Reset to default is one undoable edit, and says so.
  const reset = inspector(page).getByRole("button", {
    name: "Reset Pitch polarity to default",
  });
  await reset.focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText("Reset to default: Pitch polarity.");
  await expect(automatic).toBeChecked();
  // The button is gone with the edit; the focus went first to the setting's own control.
  await expect(reset).toHaveCount(0);
  await expect(negative).toBeFocused();
  expect((await pitch(page))?.polarity).toBeUndefined();
  await automatic.focus();
  await page.keyboard.press(`${mod}+z`);
  await expect(polite(page)).toHaveText(
    "Undid spec change: Reset Pitch polarity",
  );
  await expect(negative).toBeChecked();

  expect(await seriousViolations(page)).toEqual([]);
});

test("an_inspector_edit_shows_in_the_editor_and_an_applied_spec_in_the_inspector", async ({
  page,
}) => {
  const mod = await primary(page);
  await openMapping(page);
  const negative = inspector(page).getByRole("radio", { name: "Negative" });
  await negative.focus();
  await page.keyboard.press("Space");
  await expect.poll(async () => (await pitch(page))?.polarity).toBe("negative");

  // The Spec tab shows the inspector's edit.
  await page.getByRole("tab", { name: "Plot" }).focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
  await expect(editor).toContainText('"polarity": "negative"');

  // An applied edit in the editor shows in the inspector.
  await expect(
    page.getByRole("tabpanel", { name: "Spec" }),
  ).not.toHaveAttribute("tabindex");
  await page.keyboard.press("Tab");
  await expect(editor).toBeFocused();
  await page.keyboard.press(`${mod}+f`);
  // Find the word, leave the search panel with it selected, and type over it (a quote typed
  // over a selection would wrap it, so the word goes without its quotes).
  await page.keyboard.type("negative");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await page.keyboard.type("positive");
  await page.keyboard.press(`${mod}+Enter`);
  await expect(polite(page)).toHaveText(/^Spec applied/);
  await expect(
    inspector(page).getByRole("radio", { name: "Positive" }),
  ).toBeChecked();
});

test("sdr_17_sdr_19_the_rate_and_the_reference_tone_say_default_and_reset_whole", async ({
  page,
}) => {
  await inspector(page)
    .getByRole("button", { name: "Context cues, AUDAXIS" })
    .press("Enter");
  const pace = inspector(page).getByRole("spinbutton", { name: "Pace" });
  const reference = inspector(page).getByRole("button", {
    name: /Reference tone$/,
  });
  await expect(pace).toHaveAttribute("aria-valuenow", "3");
  await expect(pace).toHaveAccessibleDescription(/Default \(SDR-19\)\.$/);
  await expect(reference).toHaveAccessibleDescription("Default (SDR-17).");
  // A default has nothing to reset.
  const reset = inspector(page).getByRole("button", {
    name: "Reset Pace to default",
  });
  await expect(reset).toHaveCount(0);
  await pace.focus();
  await page.keyboard.press("ArrowUp");
  await expect
    .poll(async () => (await spec(page)).substrate)
    .toEqual({ time: { pace: { pointsPerSecond: 3.5 } } });
  await expect(pace).not.toHaveAccessibleDescription(/Default/);
  // The app core refuses an empty pace, so a reset takes the whole one away.
  await reset.focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText("Reset to default: Pace.");
  await expect
    .poll(async () => (await spec(page)).substrate)
    .toEqual({ time: {} });
  await expect(pace).toHaveAttribute("aria-valuenow", "3");
  await expect(pace).toHaveAccessibleDescription(/Default \(SDR-19\)\.$/);

  // The same for the reference tone.
  await reference.focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await expect
    .poll(async () => (await spec(page)).context)
    .toEqual({ reference: { kind: "zero-line" } });
  await inspector(page)
    .getByRole("button", { name: "Reset Reference tone to default" })
    .press("Enter");
  await expect(polite(page)).toHaveText("Reset to default: Reference tone.");
  await expect.poll(async () => (await spec(page)).context).toEqual({});
  await expect(reference).toHaveAccessibleDescription("Default (SDR-17).");
});

/** Types over the number at the start of a field and leaves the words after it. */
async function changeNumber(page: Page, field: Locator, text: string) {
  await field.focus();
  await field.evaluate((input: HTMLInputElement) => {
    const number = /^[-\d.,]+/.exec(input.value)?.[0] ?? "";
    input.setSelectionRange(0, number.length);
  });
  await page.keyboard.type(text);
  await page.keyboard.press("Enter");
}

test("f_391_a_field_takes_its_own_words_around_a_new_number", async ({
  page,
}) => {
  await inspector(page)
    .getByRole("button", { name: "Context cues, AUDAXIS" })
    .press("Enter");
  const pace = inspector(page).getByRole("spinbutton", { name: "Pace" });
  await expect(pace).toHaveValue("3 points per second");
  await changeNumber(page, pace, "7");
  await expect
    .poll(async () => (await spec(page)).substrate)
    .toEqual({ time: { pace: { pointsPerSecond: 7 } } });
  await expect(pace).toHaveValue("7 points per second");
  await expect(pace).not.toHaveAttribute("aria-invalid");
  // What is no number is refused, and the reason names the same words.
  await pace.focus();
  await page.keyboard.press("End");
  await page.keyboard.type("5");
  await page.keyboard.press("Enter");
  await expect(pace).toHaveAttribute("aria-invalid", "true");
  await expect(pace).toHaveAccessibleDescription(
    /^Not a number of points per second\. Type a number, with or without its unit\.$/,
  );
});

for (const [name, range, shown, after] of [
  ["midi", { midi: [48, 84] }, "84 MIDI", { midi: [48, 72] }],
  ["cents", { cents: [0, 1200] }, "1,200 cents", { cents: [0, 72] }],
  ["hertz", { hz: [20, 1400] }, "1,400 Hz", { hz: [20, 72] }],
] as const) {
  test(`f_391_a_range_in_${name}_takes_its_own_words`, async ({ page }) => {
    const written = JSON.parse(SPEC) as {
      tracks: { channels: { pitch: Record<string, unknown> } }[];
    };
    const track = written.tracks[0];
    if (track !== undefined) track.channels.pitch.range = range;
    await page.addInitScript((text) => {
      Reflect.set(window, "__SONARITHM_MOCK_SPEC__", text);
    }, JSON.stringify(written));
    await page.reload();
    await openMapping(page);
    const high = inspector(page).getByRole("spinbutton", {
      name: "Pitch range high",
    });
    await expect(high).toHaveValue(shown);
    await changeNumber(page, high, "72");
    await expect.poll(async () => (await pitch(page))?.range).toEqual(after);
  });
}

test("a_spec_migrated_in_memory_is_shown_without_editing", async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_MIGRATED__", true);
  });
  await page.reload();
  await openMapping(page);
  await expect(
    inspector(page).getByText(/This spec is from an older version/),
  ).toBeVisible();
  await expect(
    inspector(page).getByRole("spinbutton", { name: "Pitch range high" }),
  ).toBeDisabled();
});

test("f_324_choosing_audification_removes_the_channels_it_cannot_take_in_one_edit", async ({
  page,
}) => {
  await openMapping(page);
  const before = await spec(page);
  const mark = inspector(page).getByRole("button", { name: /Mark$/ });
  await mark.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toBeVisible();
  await page.keyboard.type("Audif");
  await expect(
    page.getByRole("option", { name: "Audification" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  // Which setting went, and why. Before, the spec was refused for it (SNR-SPEC-022).
  await expect(polite(page)).toContainText(
    "Removed, because the new mark does not take it: Pitch.",
  );
  expect((await spec(page)).tracks).toEqual([
    { id: "temperature", mark: "audify" },
  ]);
  await expect(mark).toBeFocused();
  await expect(
    inspector(page).getByRole("button", { name: /Pitch polarity/ }),
  ).toHaveCount(0);
  expect(await seriousViolations(page)).toEqual([]);
  // One Undo brings the mark and the channel back.
  await page.keyboard.press(`${await primary(page)}+Z`);
  await expect.poll(() => spec(page)).toEqual(before);
});
