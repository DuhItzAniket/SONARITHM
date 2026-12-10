// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// A palette command that moves the focus keeps it (keyboard §3; found by C01-T13's E2E).
// The palette gives the focus back to where it was when it closes; a command used to run
// in a race with that restore and lose, about one run in six, leaving the focus on the
// element the palette was opened from. Repeated, so a race shows.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/** Runs a palette command by its name, waiting for the palette as WebKit needs. */
async function run(page: Page, name: string): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await expect(palette).toBeVisible();
  await page.keyboard.type(name);
  await page.keyboard.press("Enter");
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
  for (let round = 0; round < 8; round += 1) {
    // Opened from another element, which the palette gives the focus back to on close.
    await announcements.focus();
    await run(page, "Go to the chart explorer");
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
  await run(page, "Repeat the last announcement");
  await expect(announcements).toBeFocused();
});
