// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The notices about the settings (F-239, ADR-0017 "Settings notices"): said once, with speech
// off too when something of the user's was lost, kept in the log, and shown until dismissed.
import type { SettingsNotice } from "@sonarithm/ipc";
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { expectNoSeriousViolations } from "./axe.ts";

const RESET =
  "Your settings file could not be used, so SONARITHM is using its default settings. Your old file was kept as settings.damaged.json.";
const KEYS =
  "This command lost its own keys, because the keys are reserved: Loop on or off. Set new keys in Preferences, Keyboard.";
const NOT_SAVED =
  "Your settings could not be saved. Changes you make to settings last only until SONARITHM closes.";
const PROJECT =
  "This project sets its own keys. They are not used, because a project cannot change your keyboard. Set keys in Preferences, Keyboard.";

const notices = (page: Page) =>
  page.getByRole("region", { name: "Notices about your settings" });
const log = (page: Page, text: string) =>
  page
    .getByRole("log", { name: "Announcements" })
    .getByRole("listitem")
    .filter({ hasText: text });
const spoken = (page: Page) =>
  page.evaluate(() => (Reflect.get(window, "__SAID__") as string[]).join("\n"));
const times = async (page: Page, text: string) =>
  (await spoken(page)).split(text).length - 1;

/** Starts the app with these notices waiting, and keeps every text a live region holds. */
async function start(page: Page, waiting: readonly SettingsNotice[]) {
  await page.addInitScript((held) => {
    Reflect.set(window, "__SONARITHM_MOCK_SETTINGS_NOTICES__", held);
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
  }, waiting);
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
}

const happen = (page: Page, notice: SettingsNotice) =>
  page.evaluate((what) => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        settingsNotice(notice: SettingsNotice): void;
      }
    ).settingsNotice(what);
  }, notice);

test("f239_the_notices_of_the_start_are_said_logged_and_shown_until_dismissed", async ({
  page,
  browserName,
}) => {
  await start(page, [
    { kind: "reset", kept: true, keptAs: "settings.damaged.json" },
    { kind: "keys_refused", source: "settings", commands: ["transport.loop"] },
  ]);
  await expect(notices(page).getByRole("listitem")).toHaveCount(2);
  await expect(notices(page)).toContainText(RESET);
  await expect(notices(page)).toContainText(KEYS);
  // Both are heard once, however close together they come, and both are in the log.
  await expect.poll(() => times(page, RESET)).toBe(1);
  await expect.poll(() => times(page, KEYS)).toBe(1);
  await expect(log(page, RESET)).toHaveCount(1);
  await expect(log(page, KEYS)).toHaveCount(1);
  // Nothing took the focus from the start's own place.
  expect(
    await page.evaluate(
      () =>
        document.activeElement
          ?.closest("[data-region]")
          ?.getAttribute("data-region") ?? null,
    ),
  ).toBe("project");
  await expectNoSeriousViolations(page, browserName);

  // F6 back into the Status region reaches them; Dismiss goes on to the next one.
  const dismiss = notices(page).getByRole("button", { name: "Dismiss" });
  await expect(dismiss.first()).toHaveAccessibleDescription(RESET);
  await dismiss.first().focus();
  await page.keyboard.press("Enter");
  await expect(notices(page).getByRole("listitem")).toHaveCount(1);
  await expect(dismiss).toBeFocused();
  await expect(dismiss).toHaveAccessibleDescription(KEYS);
  await page.keyboard.press("Enter");
  await expect(notices(page)).toHaveCount(0);
  await expect(page.getByRole("contentinfo")).toBeFocused();
  // The log keeps what was dismissed.
  await expect(log(page, RESET)).toHaveCount(1);
});

test("f239_a_later_notice_is_spoken_with_speech_off_and_shown_once", async ({
  page,
}) => {
  await start(page, []);
  await expect(notices(page)).toHaveCount(0);
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type("speech on or off");
  await page.keyboard.press("Enter");
  await expect.poll(() => times(page, "Speech off")).toBe(1);

  await happen(page, { kind: "not_saved" });
  await expect.poll(() => times(page, NOT_SAVED)).toBe(1);
  await expect(notices(page)).toContainText(NOT_SAVED);
  // Said again after a save worked in between: heard again, and still one on the page.
  await happen(page, { kind: "not_saved" });
  await expect.poll(() => times(page, NOT_SAVED)).toBe(2);
  await expect(log(page, NOT_SAVED)).toHaveCount(2);
  await expect(notices(page).getByRole("listitem")).toHaveCount(1);

  // A project's keys take nothing from the user: in the log, not spoken, not on the page.
  await happen(page, { kind: "project_keys" });
  await expect(log(page, PROJECT)).toHaveCount(1);
  await page.waitForTimeout(300);
  expect(await times(page, PROJECT)).toBe(0);
  await expect(notices(page).getByRole("listitem")).toHaveCount(1);
  expect(await spoken(page)).not.toContain("SNR message for a log");
});
