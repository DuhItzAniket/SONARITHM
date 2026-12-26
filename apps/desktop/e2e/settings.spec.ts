// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// A setting that one part of the app saves never undoes another (F-235): Preferences and
// Shift+B change only their own setting, whatever changed since the dialog opened.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import type { Settings } from "@sonarithm/ipc";

interface Mock {
  settings(): Settings;
  changeSettings(part: Partial<Settings>): void;
}

const host = (page: Page) =>
  page.evaluateHandle(() => Reflect.get(window, "__SONARITHM_MOCK__") as Mock);
const settings = async (page: Page) =>
  (await host(page)).evaluate((mock) => mock.settings());
const change = async (page: Page, part: Partial<Settings>) => {
  await (
    await host(page)
  ).evaluate((mock, changed) => {
    mock.changeSettings(changed);
  }, part);
};

const explorer = (page: Page) =>
  page.getByRole("application", { name: "Chart explorer, Readings" });

/** Opens Preferences by its key and waits until it has the settings. */
async function preferences(page: Page): Promise<Locator> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+Comma`);
  const dialog = page.getByRole("dialog", { name: "Preferences" });
  await expect(
    dialog.getByRole("button", { name: /Output device/ }),
  ).toBeEnabled();
  return dialog;
}

/** Turns the switch called `name` with the keyboard. */
async function flip(page: Page, dialog: Locator, name: string) {
  await dialog.getByRole("switch", { name }).focus();
  await page.keyboard.press("Space");
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 50 });
  });
  await page.goto("/e2e.html");
  await page.getByRole("tab", { name: "Plot" }).click();
  await expect(explorer(page)).toBeVisible();
});

test("a11y_10_braille_turned_on_in_preferences_stays_on_when_the_volume_changes", async ({
  page,
}) => {
  const dialog = await preferences(page);
  await flip(page, dialog, "Braille output");
  await expect
    .poll(async () => (await settings(page)).choices.braille)
    .toBe(true);
  await dialog.getByRole("slider", { name: "Sonification volume" }).focus();
  await page.keyboard.press("ArrowLeft");
  await expect.poll(async () => (await settings(page)).audio.volumeDb).toBe(-1);
  expect((await settings(page)).choices.braille).toBe(true);
});

/** Each control of Preferences that saves, and the setting it saves. */
const CONTROLS: readonly {
  readonly name: string;
  readonly use: (page: Page, dialog: Locator) => Promise<void>;
  readonly read: (saved: Settings) => unknown;
  readonly saved: unknown;
  /** Only Windows lets the app choose the GPU, so the switch works only there. */
  readonly windows?: boolean;
}[] = [
  {
    name: "volume",
    use: async (page, dialog) => {
      await dialog.getByRole("slider", { name: "Sonification volume" }).focus();
      await page.keyboard.press("ArrowLeft");
    },
    read: (saved) => saved.audio.volumeDb,
    saved: -1,
  },
  {
    name: "latency",
    use: async (page, dialog) => {
      await dialog
        .getByRole("textbox", { name: "Measured output latency" })
        .fill("71");
      await page.keyboard.press("Tab");
    },
    read: (saved) => saved.audio.calibratedLatencyS,
    // The one another part of the app stored is kept.
    saved: { headphones: 0.2, speakers: 0.071 },
  },
  {
    name: "gpu",
    use: (page, dialog) =>
      flip(page, dialog, "Use the high-performance GPU for plots"),
    read: (saved) => saved.gpu,
    saved: "highPerformance",
    windows: true,
  },
  {
    name: "braille_cells",
    use: async (page, dialog) => {
      await dialog
        .getByRole("textbox", { name: "Braille display cells" })
        .fill("40");
      await page.keyboard.press("Tab");
    },
    read: (saved) => saved.braille.cells,
    saved: 40,
  },
  {
    name: "single_keys",
    use: (page, dialog) =>
      flip(page, dialog, "Single-key commands in the chart explorer"),
    read: (saved) => saved.keyboard.singleKeyCommands,
    saved: false,
  },
  {
    name: "no_single_keys_preset",
    use: (_page, dialog) =>
      dialog.getByRole("button", { name: "No single-key commands" }).click(),
    read: (saved) => saved.keyboard.singleKeyCommands,
    saved: false,
  },
  {
    name: "command_keys",
    use: async (page, dialog) => {
      await dialog
        .getByRole("button", { name: "Change keys for Where am I" })
        .click();
      const recorder = page.getByRole("dialog", {
        name: "Change keys for Where am I",
      });
      await recorder.getByRole("textbox", { name: "New keys" }).focus();
      await page.keyboard.press("Shift+W");
      await recorder.getByRole("button", { name: "Save" }).click();
    },
    read: (saved) => saved.keymap["nav.whereAmI"],
    saved: "Shift+W",
  },
  {
    name: "completions",
    use: (page, dialog) => flip(page, dialog, "Show completions while typing"),
    read: (saved) => saved.editor.autoComplete,
    saved: true,
  },
];

for (const control of CONTROLS) {
  test(`preferences_${control.name}_keeps_what_changed_while_the_dialog_was_open`, async ({
    page,
  }) => {
    test.skip(
      control.windows === true &&
        !(await page.evaluate(() => navigator.userAgent.includes("Windows"))),
      "the switch is off on this system",
    );
    const dialog = await preferences(page);
    // Meanwhile, elsewhere: speech, braille, the device and its latency, the braille mode,
    // the verbosity, a profile, and another command's keys.
    const before = await settings(page);
    const elsewhere = {
      choices: { speech: false, braille: true },
      audio: {
        ...before.audio,
        device: "headphones",
        calibratedLatencyS: { headphones: 0.2 },
      },
      braille: { ...before.braille, mode: "sparkline" },
      verbosity: "verbose",
      activeProfile: "mine",
      keymap: { "nav.repeat": "Shift+R" },
    } as const satisfies Partial<Settings>;
    await change(page, elsewhere);

    await control.use(page, dialog);
    await expect
      .poll(async () => control.read(await settings(page)))
      .toEqual(control.saved);
    const after = await settings(page);
    expect(after.choices).toEqual(elsewhere.choices);
    expect(after.audio.device).toBe("headphones");
    expect(after.audio.calibratedLatencyS).toHaveProperty("headphones", 0.2);
    expect(after.braille.mode).toBe("sparkline");
    expect(after.verbosity).toBe("verbose");
    expect(after.activeProfile).toBe("mine");
    expect(after.keymap).toHaveProperty(["nav.repeat"], "Shift+R");
  });
}

test("preferences_the_default_keys_keep_every_other_setting", async ({
  page,
}) => {
  await change(page, { keymap: { "nav.repeat": "Shift+R" } });
  const dialog = await preferences(page);
  await change(page, { choices: { speech: false, braille: true } });
  await dialog.getByRole("button", { name: "Use the default keys" }).click();
  await expect.poll(async () => (await settings(page)).keymap).toEqual({});
  expect((await settings(page)).choices).toEqual({
    speech: false,
    braille: true,
  });
});

test("preferences_resetting_one_commands_keys_keeps_the_others", async ({
  page,
}) => {
  await change(page, { keymap: { "nav.repeat": "Shift+R" } });
  const dialog = await preferences(page);
  await change(page, {
    keymap: { "nav.repeat": "Shift+R", "nav.whereAmI": "Shift+W" },
    choices: { braille: true },
  });
  await dialog.getByRole("button", { name: /^Reset keys for Repeat/ }).click();
  await expect
    .poll(async () => (await settings(page)).keymap)
    .toEqual({ "nav.whereAmI": "Shift+W" });
  expect((await settings(page)).choices.braille).toBe(true);
});

test("a11y_10_a_toggle_right_after_shift_b_is_not_undone", async ({ page }) => {
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_SLOW_GET__", 300);
  });
  await explorer(page).focus();
  // Shift+B reads the settings, then saves them; B comes in between.
  await page.keyboard.press("Shift+B");
  await page.keyboard.press("b");
  await expect
    .poll(async () => (await settings(page)).braille.mode)
    .toBe("sparkline");
  await expect
    .poll(async () => (await settings(page)).choices.braille)
    .toBe(true);
});
