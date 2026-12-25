// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// A palette command decides where the focus goes (keyboard §3; found by C01-T13's E2E). The
// palette gives the focus back to the element it was opened from, then runs the command,
// all before React Aria's own restore, which would otherwise take the focus back from the
// command. Enter is also held for 100 ms, as a person holds a key: that puts React Aria in
// its keyboard mode, where the palette's field takes the focus at once, and it is how the
// first fix of this failed (in Firefox on CI, whose key presses take longer).
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/**
 * Runs a palette command by its name, waiting for the palette as WebKit needs; Enter is held
 * for `hold` ms.
 */
async function run(page: Page, name: string, hold = 0): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await expect(palette).toBeVisible();
  await page.keyboard.type(name);
  await page.keyboard.press("Enter", { delay: hold });
  await expect(palette).toHaveCount(0);
}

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
