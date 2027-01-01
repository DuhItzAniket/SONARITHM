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

async function start(
  page: Page,
  options: {
    save?: string;
    mode?: string;
    existing?: string[];
    warnings?: string[];
    compiled?: boolean;
  },
) {
  await page.addInitScript((o) => {
    // Only a compiled sound can be exported.
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", o.compiled !== false);
    if (o.save !== undefined)
      Reflect.set(window, "__SONARITHM_MOCK_SAVE__", o.save);
    if (o.mode !== undefined)
      Reflect.set(window, "__SONARITHM_MOCK_EXPORT__", o.mode);
    if (o.existing !== undefined)
      Reflect.set(window, "__SONARITHM_MOCK_EXISTING__", o.existing);
    if (o.warnings !== undefined)
      Reflect.set(window, "__SONARITHM_MOCK_EXPORT_WARNINGS__", o.warnings);
  }, options);
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
}

test("t_11_export_audio_with_its_cue_sidecar_by_keyboard", async ({ page }) => {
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
  // Progress is a bar with its value as text, not spoken step by step (A11Y-17). The focus
  // moved to it from Export, so it is never lost.
  const bar = dialog(page).getByRole("progressbar", {
    name: "Export of temps.wav",
  });
  await expect(bar).toBeVisible();
  await expect(bar).toBeFocused();
  await expect(
    bar.locator("xpath=ancestor-or-self::*[@aria-live]"),
  ).toHaveCount(0);

  // The result, said once with its length, sample rate and loudness (T-11).
  const result =
    "Exported temps.wav: 1 minute 31 seconds, 48 kilohertz, -16.1 LUFS. Cues in temps.cues.vtt.";
  await expect(polite(page)).toContainText(result);
  await expect(dialog(page).getByText(result)).toBeVisible();
  await expect(bar).toHaveAttribute("aria-valuenow", "100");

  expect(await seriousViolations(page)).toEqual([]);
  // Escape closes the dialog.
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeHidden();
});

test("f_309_the_export_tells_which_file_and_where_it_is_as_it_starts", async ({
  page,
}) => {
  await start(page, { save: SAVED });
  await page.keyboard.press(`${await primary(page)}+e`);
  const choose = dialog(page).getByRole("button", { name: "Choose file…" });
  await expect(choose).toHaveAccessibleDescription(/^No file chosen yet\./);
  await choose.focus();
  await page.keyboard.press("Enter");
  // The name is the answer to the button, which has the focus.
  await expect(choose).toBeFocused();
  await expect(choose).toHaveAccessibleDescription("File: temps.wav");
  // What the progress bar says at the moment it gets the focus.
  await page.evaluate(() => {
    const heard: string[] = [];
    Reflect.set(window, "heard", heard);
    document.addEventListener("focusin", ({ target }) => {
      if (target instanceof Element && target.role === "progressbar")
        heard.push(target.ariaValueText ?? "");
    });
  });
  const exporting = dialog(page).getByRole("button", {
    name: "Export",
    exact: true,
  });
  for (let time = 0; time < 2; time++) {
    await expect(exporting).toBeEnabled();
    await exporting.focus();
    await page.keyboard.press("Enter");
    await expect(exporting).toBeDisabled();
    await expect(
      dialog(page).getByRole("progressbar", { name: "Export of temps.wav" }),
    ).toBeFocused();
    await expect(dialog(page).getByText(/^Exported temps\.wav/)).toBeVisible();
  }
  // Not "Not started", and not the end of the export before.
  expect(
    (await page.evaluate(() => Reflect.get(window, "heard") as string[])).map(
      (text) => text.replace(/\s/g, ""),
    ),
  ).toEqual(["0%", "0%"]);
});

test("c04_t11_the_renders_warnings_are_listed_and_the_first_is_said", async ({
  page,
}) => {
  const fades = (track: string) =>
    `Track \`${track}\` has glides, and its SoundFont instrument \`piano\` fades out by itself, so a long glide can fall silent before it ends.`;
  const first = fades("a");
  const warnings = [first, fades("b"), fades("c")];
  await start(page, { save: SAVED, warnings });
  await openAndChoose(page);
  await dialog(page)
    .getByRole("button", { name: "Export", exact: true })
    .focus();
  await page.keyboard.press("Enter");
  // Said with the result, in one message: the first, and how many more there are.
  await expect(polite(page)).toContainText(
    `Cues in temps.cues.vtt. Warning: ${first} 2 more warnings are listed in the dialog.`,
  );
  await expect(polite(page)).not.toContainText("Track `b`");
  await expect(dialog(page).getByRole("listitem")).toHaveText(
    warnings.map((message) => `Warning: ${message}`),
  );
  expect(await seriousViolations(page)).toEqual([]);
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
  await expect(polite(page)).toContainText("Export cancelled.");
  // Cancel export moved the focus to the progress bar before it was disabled.
  await expect(
    dialog(page).getByRole("progressbar", { name: "Export of temps.wav" }),
  ).toBeFocused();
  await expect(cancel).toBeDisabled();
  // Export runs again with the same file.
  await expect(exporting).toBeEnabled();
});

test("a_held_enter_on_export_does_not_cancel_it", async ({ page }) => {
  await start(page, { save: SAVED, mode: "hold" });
  await openAndChoose(page);
  const exporting = dialog(page).getByRole("button", {
    name: "Export",
    exact: true,
  });
  await exporting.focus();
  // A held key repeats: the repeats reach the progress bar, which does nothing with them.
  await page.keyboard.press("Enter");
  for (let i = 0; i < 5; i++) await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText("Exporting temps.wav.");
  await expect(
    dialog(page).getByRole("progressbar", { name: "Export of temps.wav" }),
  ).toBeFocused();
  await expect(
    dialog(page).getByRole("button", { name: "Cancel export" }),
  ).toBeEnabled();
  await page.waitForTimeout(300);
  await expect(polite(page)).toHaveText("Exporting temps.wav.");
});

/** A name typed without its extension: the save dialog asked about "temps", not "temps.wav". */
const TYPED = String.raw`C:\Users\Someone\Music\temps`;

test("an_added_extension_never_replaces_a_file_unasked_cancel_keeps_it", async ({
  page,
}) => {
  await start(page, { save: TYPED, existing: ["temps.wav"] });
  await openAndChoose(page);
  await expect(dialog(page).getByText("File: temps.wav")).toBeVisible();
  const exporting = dialog(page).getByRole("button", {
    name: "Export",
    exact: true,
  });
  await exporting.focus();
  await page.keyboard.press("Enter");
  const alert = page.getByRole("alertdialog", {
    name: "temps.wav already exists. Replace it?",
  });
  await expect(alert).toBeVisible();
  // Cancel is the default: Enter keeps the file.
  await expect(alert.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(alert).toBeHidden();
  await expect(polite(page)).toHaveText("");
  await expect(assertive(page)).toHaveText("");
  await expect(exporting).toBeEnabled();
  // The focus is back where it was before the question, in the export dialog.
  await expect(
    dialog(page).getByRole("progressbar", { name: "Export of temps.wav" }),
  ).toBeFocused();
});

test("an_added_extension_replaces_the_file_once_confirmed", async ({
  page,
}) => {
  await start(page, { save: TYPED, existing: ["temps.wav"] });
  await openAndChoose(page);
  const exporting = dialog(page).getByRole("button", {
    name: "Export",
    exact: true,
  });
  await exporting.focus();
  await page.keyboard.press("Enter");
  const alert = page.getByRole("alertdialog", {
    name: "temps.wav already exists. Replace it?",
  });
  await expect(alert).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(alert.getByRole("button", { name: "Replace" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(alert).toBeHidden();
  await expect(polite(page)).toContainText(/Exported temps\.wav:/);
});

test("a_name_chosen_with_its_extension_is_replaced_as_the_save_dialog_asked", async ({
  page,
}) => {
  // The OS dialog asked about temps.wav itself, so there is no second question.
  await start(page, { save: SAVED, existing: ["temps.wav"] });
  await openAndChoose(page);
  const exporting = dialog(page).getByRole("button", {
    name: "Export",
    exact: true,
  });
  await exporting.focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(/Exported temps\.wav:/);
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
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

test("without_a_sound_the_export_is_refused_and_says_so", async ({ page }) => {
  await start(page, { save: SAVED, compiled: false });
  await openAndChoose(page);
  await dialog(page)
    .getByRole("button", { name: "Export", exact: true })
    .focus();
  await page.keyboard.press("Enter");
  await expect(assertive(page)).toHaveText(
    "Export not started: There is no compiled Score to export.",
  );
});
