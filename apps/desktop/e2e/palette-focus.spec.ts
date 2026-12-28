// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// A palette command decides where the focus goes (keyboard §3; found by C01-T13's E2E). The
// palette gives the focus back to the element it was opened from, then runs the command,
// all before React Aria's own restore, which would otherwise take the focus back from the
// command. Enter is also held for 100 ms, as a person holds a key: that puts React Aria in
// its keyboard mode, where the palette's field takes the focus at once, and it is how the
// first fix of this failed (in Firefox on CI, whose key presses take longer).
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { runCommand } from "./command-palette.ts";
import { holdFrames } from "./frames.ts";

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/** Runs a palette command by its name, and waits until the palette has gone. */
async function run(page: Page, name: string, hold = 0): Promise<void> {
  await runCommand(page, name, hold);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toHaveCount(0);
}

/**
 * How a button was pressed before a dialog opens. After a screen reader's press, React Aria
 * gives a new dialog's field its focus a frame late. After Space it never did.
 */
const PRESSED = {
  with_space: (button: Locator) => button.press("Space"),
  by_a_screen_reader: (button: Locator) =>
    button.evaluate((element: HTMLElement) => {
      element.focus();
      element.click();
    }),
} as const;

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 6 });
  });
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("application", { name: "Chart explorer, Readings" }),
  ).toBeVisible();
});

test("keyboard_3_a_palette_command_that_moves_the_focus_keeps_it", async ({
  page,
}) => {
  const explorer = page.getByRole("application", {
    name: "Chart explorer, Readings",
  });
  const announcements = page.getByRole("tab", { name: "Announcements" });
  for (const hold of [0, 100, 0, 100, 100, 0, 100, 0]) {
    // Opened from another element, which the palette gives the focus back to on close.
    await announcements.focus();
    await run(page, "Go to the chart explorer", hold);
    await expect(explorer).toBeFocused();
    // Still there once every restore and frame has run.
    await page.waitForTimeout(150);
    await expect(explorer).toBeFocused();
  }
});

test("keyboard_3_a_palette_command_that_moves_no_focus_leaves_it_where_it_was", async ({
  page,
}) => {
  const announcements = page.getByRole("tab", { name: "Announcements" });
  await announcements.focus();
  // "Repeat the last announcement" says something and moves nothing.
  for (const hold of [0, 100, 100]) {
    await run(page, "Repeat the last announcement", hold);
    await expect(announcements).toBeFocused();
  }
});

test("keyboard_3_a_dialog_a_palette_command_opens_returns_the_focus_to_the_palettes_opener", async ({
  page,
}) => {
  const announcements = page.getByRole("tab", { name: "Announcements" });
  const preferences = page.getByRole("dialog", { name: "Preferences" });
  await announcements.focus();
  for (const hold of [0, 100, 100]) {
    await run(page, "Preferences", hold);
    await expect(preferences).toBeVisible();
    // The focus is in the dialog, and Escape gives it back to where the palette came from.
    await expect
      .poll(() =>
        preferences.evaluate((dialog) =>
          dialog.contains(document.activeElement),
        ),
      )
      .toBe(true);
    await page.keyboard.press("Escape");
    await expect(preferences).toHaveCount(0);
    await expect(announcements).toBeFocused();
  }
});

/** Reads the page again with a sound, so that Loop can be pressed, and presses it. */
async function pressLoop(
  page: Page,
  press: (button: Locator) => Promise<void>,
): Promise<Locator> {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  });
  await page.reload();
  const loop = page.getByRole("button", { name: "Loop" });
  await expect(loop).toBeEnabled();
  await press(loop);
  await expect(loop).toHaveAttribute("aria-pressed", "true");
  await expect(loop).toBeFocused();
  return loop;
}

for (const [how, press] of Object.entries(PRESSED)) {
  test(`f_342_keys_typed_as_the_palette_opens_are_its_own_after_a_button_pressed_${how}`, async ({
    page,
  }) => {
    const loop = await pressLoop(page, press);
    const shortcut = `${await primary(page)}+Shift+P`;
    const release = await holdFrames(page);
    // A person who knows the command: the shortcut, its name and Enter, waiting for nothing.
    await page.keyboard.press(shortcut);
    await page.keyboard.type("Go to the chart explorer");
    await page.keyboard.press("Enter");
    await release();
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await expect(
      page.getByRole("application", { name: /^Chart explorer/ }),
    ).toBeFocused();
    // And the Enter was not the button's, which had the focus until then.
    await expect(loop).toHaveAttribute("aria-pressed", "true");
  });
}

test("f_342_keys_typed_as_another_dialog_opens_are_its_field_s", async ({
  page,
}) => {
  await pressLoop(page, PRESSED.by_a_screen_reader);
  const shortcut = `${await primary(page)}+O`;
  const release = await holdFrames(page);
  await page.keyboard.press(shortcut);
  await page.keyboard.type("C:/data/temps.csv");
  const field = page
    .getByRole("dialog", { name: "Open a project, data or chart file" })
    .getByRole("textbox");
  await expect(field).toHaveValue("C:/data/temps.csv");
  await release();
  await expect(field).toBeFocused();
  await expect(field).toHaveValue("C:/data/temps.csv");
});
