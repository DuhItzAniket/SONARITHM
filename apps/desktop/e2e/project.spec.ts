// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The project UI by keyboard alone (B05-T09).
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { expectNoSeriousViolations } from "./axe.ts";
import { startOutsideRegions } from "./keyboard.ts";

const fileButton = (page: Page) =>
  page.getByRole("button", { name: "File", exact: true });

const menu = (page: Page) => page.getByRole("menu", { name: "File" });

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page
      .getByRole("tabpanel", { name: "Plot" })
      .locator('[data-state="ready"]', { hasText: "No dataset is open." }),
  ).toBeVisible();
});

test("b05_t09_the_file_menu_runs_a_command_and_gets_the_focus_back", async ({
  page,
  browserName,
}) => {
  await fileButton(page).focus();
  await page.keyboard.press("Enter");
  await expect(menu(page)).toBeVisible();
  const open = menu(page).getByRole("menuitem", {
    name: "Open a data or chart file…",
  });
  await expect(open).toBeFocused();
  // The current key is the item's description, not part of its name.
  await expect(open).toHaveAccessibleDescription(/^(Ctrl\+O|⌘O|Cmd\+O)$/);
  await expectNoSeriousViolations(page, browserName);

  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", {
    name: "Open a data or chart file",
  });
  await expect(menu(page)).toHaveCount(0);
  // The dialog keeps the focus: the closing menu does not take it back.
  await expect(dialog.getByRole("textbox", { name: "File" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(fileButton(page)).toBeFocused();
});

test("b05_t09_escape_closes_the_file_menu_and_returns_to_its_button", async ({
  page,
}) => {
  await fileButton(page).focus();
  await page.keyboard.press("ArrowDown");
  await expect(menu(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(menu(page)).toHaveCount(0);
  await expect(fileButton(page)).toBeFocused();
});

test("b05_t09_f6_still_lands_on_play_once_there_is_a_score", async ({
  page,
}) => {
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        loadScore(durationS: number): void;
      }
    ).loadScore(4);
  });
  const play = page
    .getByRole("toolbar", { name: "Transport" })
    .getByRole("button", { name: "Play" });
  await expect(play).toBeEnabled();
  await startOutsideRegions(page);
  await page.keyboard.press("F6");
  await expect(play).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(fileButton(page)).toBeFocused();
});
