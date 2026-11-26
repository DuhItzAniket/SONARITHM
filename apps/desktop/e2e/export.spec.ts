// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The export dialog (B05-T05; FR-100, FR-101; A11Y-17, A11Y-24, A11Y-29; T-11; ADR-0033).
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

/** A path with a folder in it: only the file's name may ever be shown (rule 9). */
const SAVED = String.raw`C:\Users\Someone\Music\temps.wav`;

const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const assertive = (page: Page) =>
  page.locator('[data-announcer] [aria-live="assertive"]');
const dialog = (page: Page) =>
  page.getByRole("dialog", { name: "Export audio" });

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/** Opens the dialog with Primary+E and chooses the file by keyboard. */
async function openAndChoose(page: Page) {
  await page.keyboard.press(`${await primary(page)}+e`);
  await expect(dialog(page)).toBeVisible();
  const choose = dialog(page).getByRole("button", { name: "Choose file…" });
  await choose.focus();
  await page.keyboard.press("Enter");
}

async function start(page: Page, options: { save?: string; mode?: string }) {
  await page.addInitScript((o) => {
    if (o.save !== undefined)
      Reflect.set(window, "__SONARITHM_MOCK_SAVE__", o.save);
    if (o.mode !== undefined)
      Reflect.set(window, "__SONARITHM_MOCK_EXPORT__", o.mode);
  }, options);
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
}

test("t_11_export_audio_with_its_cue_sidecar_by_keyboard", async ({
  page,
  browserName,
}) => {
  await start(page, { save: SAVED });
  await openAndChoose(page);
  await expect(dialog(page).getByText("File: temps.wav")).toBeVisible();
  // The folder never shows.
  await expect(dialog(page)).not.toContainText("Music");
  // The cue sidecar is on by default (A11Y-24).
  await expect(
    dialog(page).getByRole("switch", {
      name: "Write the cue sidecar (WebVTT)",
    }),
  ).toBeChecked();

  const exporting = dialog(page).getByRole("button", {
    name: "Export",
    exact: true,
  });
  await exporting.focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText("Exporting temps.wav.");
  // Progress is a bar with its value as text, not spoken step by step (A11Y-17).
  const bar = dialog(page).getByRole("progressbar", {
    name: "Exporting temps.wav",
  });
  await expect(bar).toBeVisible();
  await expect(
    bar.locator("xpath=ancestor-or-self::*[@aria-live]"),
  ).toHaveCount(0);

  // The result, said once with its length, sample rate and loudness (T-11).
  const result =
    "Exported temps.wav: 1 minute 31 seconds, 48 kilohertz, -16.1 LUFS. Cues in temps.cues.vtt.";
  await expect(polite(page)).toHaveText(result);
  await expect(dialog(page).getByText(result)).toBeVisible();
  await expect(bar).toHaveAttribute("aria-valuenow", "100");

  if (browserName !== "firefox") {
    expect(await seriousViolations(page)).toEqual([]);
  }
  // Escape closes the dialog.
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeHidden();
});

test("a_cancelled_save_dialog_changes_nothing_and_says_nothing_alarming", async ({
  page,
}) => {
  await start(page, {});
  await openAndChoose(page);
  await expect(dialog(page).getByText(/No file chosen yet/)).toBeVisible();
  await expect(
    dialog(page).getByRole("button", { name: "Export", exact: true }),
  ).toBeDisabled();
  await expect(polite(page)).toHaveText("");
  await expect(assertive(page)).toHaveText("");
  // The focus stays in the dialog, on the button that opened the save dialog.
  await expect(
    dialog(page).getByRole("button", { name: "Choose file…" }),
  ).toBeFocused();
});

test("cancel_stops_a_running_export_and_says_so", async ({ page }) => {
  await start(page, { save: SAVED, mode: "hold" });
  await openAndChoose(page);
  const exporting = dialog(page).getByRole("button", {
    name: "Export",
    exact: true,
  });
  await exporting.focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText("Exporting temps.wav.");
  const cancel = dialog(page).getByRole("button", { name: "Cancel export" });
  await expect(cancel).toBeEnabled();
  await cancel.focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText("Export cancelled.");
  await expect(
    dialog(page).getByRole("button", { name: "Export again" }),
  ).toBeVisible();
});

test("a_failed_export_is_said_at_once_with_its_cause", async ({ page }) => {
  await start(page, { save: SAVED, mode: "fail" });
  await openAndChoose(page);
  const exporting = dialog(page).getByRole("button", {
    name: "Export",
    exact: true,
  });
  await exporting.focus();
  await page.keyboard.press("Enter");
  await expect(assertive(page)).toHaveText(
    "Export failed: Could not write temps.wav: the disk is full. Free some space and export again.",
  );
  await expect(dialog(page).getByText(/^Export failed:/)).toBeVisible();
});
