// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The section "Music, AXONOTE" of the inspector by keyboard (C04-T09; SDR-10, SDR-29,
// A11Y-15, A11Y-29; keyboard-and-navigation §5.8).
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

const spec = (more: object = {}) => ({
  specVersion: "0.4",
  data: { source: { kind: "dataset", id: "mock-1" } },
  tracks: [
    {
      id: "temperature",
      mark: "tone",
      channels: { pitch: { field: "temperature" } },
    },
  ],
  ...more,
});

interface Mock {
  specText(): string | null;
  commands(): string[];
}

type Written = ReturnType<typeof spec> & {
  readonly mode?: string;
  readonly music?: unknown;
  readonly tracks: readonly { readonly instrument?: string }[];
};
const written = async (page: Page): Promise<Written> =>
  JSON.parse(
    (await page.evaluate(() =>
      (Reflect.get(window, "__SONARITHM_MOCK__") as Mock).specText(),
    )) ?? "{}",
  ) as Written;
const previews = async (page: Page) =>
  (
    await page.evaluate(() =>
      (Reflect.get(window, "__SONARITHM_MOCK__") as Mock).commands(),
    )
  ).filter((command) => command === "instrument_preview").length;

const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const inspector = (page: Page) =>
  page.getByRole("complementary", { name: "Inspector" });
const instrument = (page: Page) =>
  inspector(page).getByRole("button", { name: /Instrument$/ });
const scale = (page: Page) =>
  inspector(page).getByRole("button", { name: /Scale$/ });
const hear = (page: Page) =>
  inspector(page).getByRole("button", { name: "Hear this instrument" });

async function start(page: Page, text: object = spec()): Promise<void> {
  await page.addInitScript((json) => {
    Reflect.set(window, "__SONARITHM_MOCK_SPEC__", json);
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 100 });
  }, JSON.stringify(text));
  await page.goto("/e2e.html");
  const header = inspector(page).getByRole("button", {
    name: "Music, AXONOTE",
  });
  await header.press("Enter");
  await expect(header).toHaveAttribute("aria-expanded", "true");
}

/** Chooses `name` in `select` with the keyboard. */
async function choose(page: Page, select: Locator, name: string | RegExp) {
  await select.focus();
  await page.keyboard.press("Enter");
  const option = page.getByRole("option", { name });
  await expect(option).toBeVisible();
  // The list opens at the chosen option, which can be below the wanted one.
  await page.keyboard.press("Home");
  for (let i = 0; i < 16; i += 1) {
    if (await option.evaluate((e) => e === document.activeElement)) break;
    await page.keyboard.press("ArrowDown");
  }
  await expect(option).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toHaveCount(0);
}

test("sdr_10_a_scale_is_led_to_chosen_and_its_cost_said_by_keyboard", async ({
  page,
}) => {
  await start(page);
  // Analysis mode has no scale, says why, and leads to the mode that has.
  await expect(scale(page)).toHaveCount(0);
  await expect(
    inspector(page).getByText(
      "Analysis mode keeps pitch continuous, so that you can read exact values. A scale is for Presentation mode.",
    ),
  ).toBeVisible();
  await inspector(page)
    .getByRole("button", { name: "Change to Presentation mode" })
    .press("Enter");
  await expect
    .poll(async () => (await written(page)).mode)
    .toBe("presentation");
  // The button went away; the scale has the focus (KB-05).
  await expect(scale(page)).toBeFocused();
  await expect(scale(page)).toHaveAccessibleDescription(
    "Every value keeps its own pitch.",
  );

  // Each choice says how many pitches it leaves, before it is chosen.
  await choose(page, scale(page), "Major pentatonic, 9 pitches");
  await expect
    .poll(async () => (await written(page)).music)
    .toEqual({ quantize: { scale: "C major pentatonic" } });
  await expect(scale(page)).toBeFocused();
  await expect(scale(page)).toHaveAccessibleDescription(
    "9 different pitches between 400 and 1,400 hertz. Values can sound the same if they lie closer together than 15 percent of the range. Each pitch moves by up to 165 cents.",
  );
  await expect(
    inspector(page).getByText("Tuning: twelve equal steps in an octave."),
  ).toBeVisible();

  const tonic = inspector(page).getByRole("button", { name: /Starts on$/ });
  await choose(page, tonic, "F sharp, G flat");
  await expect
    .poll(async () => (await written(page)).music)
    .toEqual({ quantize: { scale: "F# major pentatonic" } });
  expect(await seriousViolations(page)).toEqual([]);

  // None takes away all that was written.
  await choose(page, scale(page), "None: continuous pitch");
  await expect.poll(async () => (await written(page)).music).toBeUndefined();
  await expect(tonic).toHaveCount(0);
});

test("sdr_29_the_instrument_is_chosen_in_any_mode_and_reset", async ({
  page,
}) => {
  await start(page);
  await expect(instrument(page)).toHaveAccessibleDescription(
    "A struck sound that fades within the note. Default (SDR-29).",
  );
  await choose(page, instrument(page), "Soft pad");
  await expect
    .poll(async () => (await written(page)).tracks[0]?.instrument)
    .toBe("soft-pad");
  await expect(instrument(page)).toHaveAccessibleDescription(
    "A dark sound that starts and ends slowly. A proposal that listeners have not tested yet.",
  );
  await inspector(page)
    .getByRole("button", { name: "Reset Instrument to default" })
    .press("Enter");
  await expect
    .poll(async () => (await written(page)).tracks[0]?.instrument)
    .toBeUndefined();
  await expect(instrument(page)).toBeFocused();
});

test("a11y_15_an_instrument_sounds_only_when_its_button_is_pressed", async ({
  page,
}) => {
  await start(page);
  await instrument(page).focus();
  await page.keyboard.press("Enter");
  for (let i = 0; i < 4; i += 1) await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Escape");
  await choose(page, instrument(page), "Sine");
  await hear(page).focus();
  expect(await previews(page)).toBe(0);
  await page.keyboard.press("Enter");
  await expect.poll(() => previews(page)).toBe(1);
  // What sounds needs no words.
  await expect(polite(page)).not.toHaveText(/instrument/i);
});

test("a_scale_that_only_the_spec_can_state_is_shown_and_stays", async ({
  page,
}) => {
  const custom = {
    quantize: { scale: { tonic: "D", cents: [0, 150, 350, 700] } },
  };
  await start(page, spec({ mode: "presentation", music: custom }));
  await expect(scale(page)).toContainText("Custom, from the spec");
  await expect(
    inspector(page).getByRole("button", { name: /Starts on$/ }),
  ).toHaveCount(0);
  await scale(page).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  expect((await written(page)).music).toEqual(custom);
});
