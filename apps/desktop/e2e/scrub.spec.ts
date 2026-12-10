// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Scrubbing without a drag (B06-T06; A11Y-26): Back and Forward 5 seconds and a typed
// time, each said once; repeated seeks keep one history entry (keyboard §9.1).
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { expectNoSeriousViolations } from "./axe.ts";

const toolbar = (page: Page) =>
  page.getByRole("toolbar", { name: "Transport" });

const position = (page: Page) =>
  page.evaluate(() => {
    const mock = Reflect.get(window, "__SONARITHM_MOCK__") as {
      transport(): { positionS: number };
    };
    return mock.transport().positionS;
  });

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        loadScore(durationS: number): void;
      }
    ).loadScore(60);
  });
});

test("a11y_26_back_and_forward_step_five_seconds_and_say_where", async ({
  page,
}) => {
  const polite = page.locator('[data-announcer] [aria-live="polite"]');
  const forward = toolbar(page).getByRole("button", {
    name: "Forward 5 seconds",
  });
  await expect(forward).toBeEnabled();
  await forward.focus();
  await page.keyboard.press("Enter");
  await expect.poll(() => position(page)).toBe(5);
  await expect(polite).toHaveText("At 5 seconds");
  await page.keyboard.press("Enter");
  await expect.poll(() => position(page)).toBe(10);
  await toolbar(page).getByRole("button", { name: "Back 5 seconds" }).focus();
  await page.keyboard.press("Enter");
  await expect.poll(() => position(page)).toBe(5);
  await expect(polite).toHaveText("At 5 seconds");
  // Three seeks, one history entry: the position last heard.
  await expect(
    page
      .getByRole("log", { name: "Announcements" })
      .getByRole("listitem")
      .filter({ hasText: /^At / }),
  ).toHaveText(["At 5 seconds"]);
});

test("b06_t06_forward_moves_from_where_the_playhead_really_is", async ({
  page,
}) => {
  // Playback moved the playhead to 20 s since the last state the UI saw (0 s).
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        setPosition(positionS: number): void;
      }
    ).setPosition(20);
  });
  const forward = toolbar(page).getByRole("button", {
    name: "Forward 5 seconds",
  });
  await expect(forward).toBeEnabled();
  await forward.focus();
  await page.keyboard.press("Enter");
  await expect.poll(() => position(page)).toBe(25);
  // The position said is the reply's, not 5 s from the stale state.
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText("At 25 seconds");
});

test("a11y_26_go_to_a_typed_time_inside_the_score", async ({
  page,
  browserName,
}) => {
  // Enabled once the loaded Score's clock anchor has reached the toolbar.
  const goTo = toolbar(page).getByRole("button", { name: "Go to time…" });
  await expect(goTo).toBeEnabled();
  await goTo.focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Go to a time" });
  const field = dialog.getByRole("textbox", { name: "Time" });
  await expect(field).toBeFocused();
  await expect(field).toHaveAccessibleDescription(/from 0 to 60 seconds/);
  // Outside the Score: refused in the field, nothing moves.
  await field.fill("1:15");
  await page.keyboard.press("Enter");
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await expect(dialog).toContainText("Choose a time from 0 to 60 seconds.");
  expect(await position(page)).toBe(0);
  // F-226: Firefox's axe scan after named lookups goes through the helper (#528).
  await expectNoSeriousViolations(page, browserName);
  // Minutes and seconds inside it.
  await field.fill("0:42");
  await page.keyboard.press("Enter");
  await expect(dialog).toBeHidden();
  await expect.poll(() => position(page)).toBe(42);
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText("At 42 seconds");
});
