// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The playback speed (FR-050; keyboard §5.3): a menu in the transport toolbar, Shift+Up and
// Shift+Down in the chart explorer, and palette commands, each said once; unavailable, with
// the reason, while a live stream is heard.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { expectNoSeriousViolations } from "./axe.ts";
import { startListening, stopListening } from "./live.ts";

interface SpeedMock {
  loadScore(durationS: number): void;
  transport(): { speed: number };
  commands(): string[];
  hold(command: string): void;
  release(command: string): void;
}

const speed = (page: Page) =>
  page.evaluate(
    () =>
      (Reflect.get(window, "__SONARITHM_MOCK__") as SpeedMock).transport()
        .speed,
  );
const asked = (page: Page) =>
  page.evaluate(
    () =>
      (Reflect.get(window, "__SONARITHM_MOCK__") as SpeedMock)
        .commands()
        .filter((command) => command === "transport_set_speed").length,
  );
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const button = (page: Page) =>
  page
    .getByRole("toolbar", { name: "Transport" })
    .getByRole("button", { name: /^Speed:/ });

async function run(page: Page, name: string): Promise<void> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(name);
  await page.keyboard.press("Enter");
}

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
  await page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as SpeedMock).loadScore(60);
  });
});

test("fr_050_the_speed_menu_works_from_the_keyboard", async ({
  page,
  browserName,
}) => {
  await expect(button(page)).toHaveText("Speed: normal");
  // One Tab stop with the rest of the toolbar: the arrows reach it.
  const goToTime = page.getByRole("button", { name: "Go to time" });
  // A button that is still disabled takes no focus.
  await expect(goToTime).toBeEnabled();
  await goToTime.focus();
  await page.keyboard.press("ArrowRight");
  await expect(button(page)).toBeFocused();
  await page.keyboard.press("Enter");
  const menu = page.getByRole("menu", { name: "Speed: normal" });
  const normal = menu.getByRole("menuitemradio", { name: "Normal" });
  await expect(normal).toBeFocused();
  await expect(normal).toHaveAttribute("aria-checked", "true");
  await expect(
    menu.getByRole("group", {
      name: "Pitch stays the same, except for audified data",
    }),
  ).toBeVisible();
  // The values the app core accepts, from 0.25 to 4.
  await expect(menu.getByRole("menuitemradio")).toHaveText([
    "0.25 times",
    "0.5 times",
    "0.75 times",
    "Normal",
    "1.25 times",
    "1.5 times",
    "2 times",
    "3 times",
    "4 times",
  ]);
  await expectNoSeriousViolations(page, browserName);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(menu).toHaveCount(0);
  await expect.poll(() => speed(page)).toBe(1.5);
  await expect(button(page)).toHaveText("Speed: 1.5 times");
  await expect(button(page)).toBeFocused();
  await expect(polite(page)).toHaveText("Playback speed 1.5 times normal");
  await expectNoSeriousViolations(page, browserName);
});

test("fr_050_the_commands_step_the_speed_and_stop_at_the_ends", async ({
  page,
}) => {
  await run(page, "Play slower");
  await expect(polite(page)).toHaveText("Playback speed 0.75 times normal");
  await run(page, "Play at normal speed");
  await expect(polite(page)).toHaveText("Playback speed normal");
  for (let i = 0; i < 5; i += 1) await run(page, "Play faster");
  await expect.poll(() => speed(page)).toBe(4);
  const before = await asked(page);
  await run(page, "Play faster");
  await expect(polite(page)).toHaveText(
    "Playback speed 4 times normal, the fastest",
  );
  expect(await asked(page)).toBe(before);
});

test("fr_050_quick_steps_in_the_explorer_add_up", async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 12 });
  });
  await page.reload();
  const explorer = page.getByRole("application", { name: /^Chart explorer/ });
  await explorer.focus();
  const mock = (method: "hold" | "release") =>
    page.evaluate((name) => {
      (Reflect.get(window, "__SONARITHM_MOCK__") as SpeedMock)[name](
        "transport_set_speed",
      );
    }, method);
  // The app core has not answered the first press when the others come.
  await mock("hold");
  for (let i = 0; i < 3; i += 1) await page.keyboard.press("Shift+ArrowUp");
  await mock("release");
  await expect.poll(() => speed(page)).toBe(2);
  await expect(polite(page)).toHaveText("Playback speed 2 times normal");
  await page.keyboard.press("Shift+ArrowDown");
  await expect.poll(() => speed(page)).toBe(1.5);
  await expect(explorer).toBeFocused();
  // Many steps, one line in the history: the speed last heard.
  await expect(
    page
      .getByRole("log", { name: "Announcements" })
      .getByRole("listitem")
      .filter({ hasText: /^Playback speed/ }),
  ).toHaveText(["Playback speed 1.5 times normal"]);
});

test("fr_050_live_sound_has_no_speed_and_says_why", async ({
  page,
  browserName,
}) => {
  const why =
    "The playback speed cannot be changed while a live stream is heard.";
  await startListening(page);
  // Connecting has shown the Streams tab; the log is checked below.
  await page.getByRole("tab", { name: "Announcements" }).press("Enter");
  await expect(button(page)).toHaveAttribute("aria-disabled", "true");
  await expect(button(page)).toHaveAccessibleDescription(why);
  await expect(page.getByRole("banner").getByText(why)).toBeVisible();
  await expectNoSeriousViolations(page, browserName);
  // Reachable, and a press gives the reason and opens nothing.
  await button(page).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText(why);
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(button(page)).toBeFocused();
  await run(page, "Play faster");
  await expect(
    page
      .getByRole("log", { name: "Announcements" })
      .getByRole("listitem")
      .filter({ hasText: why }),
  ).toHaveCount(2);
  expect(await asked(page)).toBe(0);

  await stopListening(page);
  // The refused press does not open the menu after all.
  await page.waitForTimeout(300);
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(button(page)).not.toHaveAttribute("aria-disabled", "true");
  await run(page, "Play faster");
  await expect.poll(() => speed(page)).toBe(1.25);
});
