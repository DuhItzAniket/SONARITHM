// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The correction view by keyboard alone (C02-T11; task T-17; ADR-0017 "Chart points and
// edits", keyboard-and-navigation §5.12): find a low-confidence point, hear it, correct it
// and hear it said as edited; the overlay and the table stay on one point; the correction
// file exports and imports.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { expectNoSeriousViolations } from "./axe.ts";

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');

const commands = (page: Page) =>
  page.evaluate(() =>
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as { commands(): string[] }
    ).commands(),
  );

/** Runs a palette command by its name, waiting for the palette as WebKit needs. */
async function run(page: Page, name: string): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(name);
  await page.keyboard.press("Enter");
}

/** Types `value` into the field named `name`, over what it holds. */
async function setField(page: Page, name: string, value: string) {
  const field = page
    .getByRole("textbox", { name, exact: true })
    .or(page.getByRole("spinbutton", { name, exact: true }));
  await field.focus();
  await field.selectText();
  await page.keyboard.type(value);
  await page.keyboard.press("Tab");
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 6, chart: true });
  });
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("application", { name: /^Chart explorer/ }),
  ).toBeVisible();
});

test("c02_t11_a_low_confidence_point_is_found_heard_corrected_and_said_as_edited", async ({
  page,
  browserName,
}) => {
  await run(page, "Points");
  const table = page.getByRole("grid", { name: "Points of Readings" });
  await expect(table).toBeVisible();
  await expect(
    page.getByRole("img", { name: "Readings, with 6 points marked" }),
  ).toBeVisible();
  await expectNoSeriousViolations(page, browserName);

  // Sorting by provenance puts the least certain point first.
  await table.getByRole("columnheader", { name: /^Provenance/ }).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("Sorted by Provenance, ascending");
  const first = table.getByRole("row").nth(1);
  await expect(first.getByRole("rowheader")).toHaveText("Series 1#3");
  // Focusing it moves the cursor there, which plays its cue; table and overlay agree.
  await first.getByRole("rowheader").focus();
  await expect.poll(() => commands(page)).toContain("cursor_set");
  await expect(first).toHaveAttribute("aria-selected", "true");
  await expect(
    page.locator('[data-point="Series 1#3"][data-selected]'),
  ).toHaveCount(1);

  // Correct it, and hear it said from the new reading as edited.
  await setField(page, "New value", "50");
  await page.getByRole("button", { name: "Correct value" }).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("Series 1#3: 50, edited");
  await expect(
    page.locator('[data-point="Series 1#3"][data-kind="edited"]'),
  ).toHaveCount(1);

  // The next point of lowest confidence, after the cursor.
  await run(page, "Next point of lowest confidence");
  await expect(table.getByRole("row", { name: /Series 1#4/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
});

test("c02_t11_the_correction_file_exports_and_imports_with_a_preview", async ({
  page,
}) => {
  await run(page, "Points");
  await setField(page, "Export to", "C:/charts/rain.corrections.json");
  await page.getByRole("button", { name: "Export" }).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "Corrections exported to rain.corrections.json.",
  );
  await setField(page, "Import from", "C:/charts/shared.json");
  await page.getByRole("button", { name: "Preview" }).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "2 edits apply; one conflicts with an edit here; 0 are here already.",
  );
  await page.getByRole("button", { name: "Import", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("2 edits imported.");
  expect(await commands(page)).toContain("corrections_import");
});

/** The mock host's test hooks for the correction view. */
interface PointsMock {
  imageSends(): number;
  undoCorrection(): void;
}
const imageSends = (page: Page) =>
  page.evaluate(() =>
    (Reflect.get(window, "__SONARITHM_MOCK__") as PointsMock).imageSends(),
  );
const undoElsewhere = (page: Page) =>
  page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as PointsMock).undoCorrection();
  });

test("c02_t11_after_a_delete_the_next_row_has_the_focus_and_a_second_press_does_nothing", async ({
  page,
}) => {
  await run(page, "Points");
  const table = page.getByRole("grid", { name: "Points of Readings" });
  await table.getByRole("rowheader", { name: "Series 1#2" }).focus();
  const remove = page.getByRole("button", { name: "Delete point" });
  await remove.focus();
  const imagesBefore = await imageSends(page);
  // Two presses at once: the second, while the first is under way, does nothing.
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "Series 1#2 deleted. Series 1#3 selected.",
  );
  await expect(
    table.getByRole("rowheader", { name: "Series 1#3" }),
  ).toBeFocused();
  await expect(table.getByRole("row")).toHaveCount(1 + 5);
  expect(
    (await commands(page)).filter((c) => c === "chart_point_edit"),
  ).toHaveLength(1);
  // The image came with the first load only: reading the points again leaves it out.
  expect(await imageSends(page)).toBe(imagesBefore);

  // The last row's delete gives the focus to the one before it.
  await table.getByRole("rowheader", { name: "Series 1#5" }).focus();
  await remove.focus();
  await page.keyboard.press("Enter");
  await expect(
    table.getByRole("rowheader", { name: "Series 1#4" }),
  ).toBeFocused();
});

test("c02_t11_an_undo_elsewhere_reads_the_points_again_and_a_new_point_gets_a_new_id", async ({
  page,
}) => {
  await run(page, "Points");
  const table = page.getByRole("grid", { name: "Points of Readings" });
  await setField(page, "x", "Jul");
  await setField(page, "Value", "20");
  await page.getByRole("button", { name: "Add point" }).focus();
  await page.keyboard.press("Enter");
  await expect(table.getByRole("rowheader", { name: "+e1" })).toBeVisible();
  // Undone from the history, not from this view: the tab reads its points again.
  await undoElsewhere(page);
  await expect(table.getByRole("rowheader", { name: "+e1" })).toHaveCount(0);
  await setField(page, "x", "Jul");
  await setField(page, "Value", "25");
  await page.getByRole("button", { name: "Add point" }).focus();
  await page.keyboard.press("Enter");
  await expect(table.getByRole("rowheader", { name: "+e2" })).toBeVisible();
  await expect(table.getByRole("rowheader", { name: "+e1" })).toHaveCount(0);
});

test("c02_t11_undo_and_redo_of_a_correction_say_correction_not_spec_change", async ({
  page,
}) => {
  const mod = await primary(page);
  await run(page, "Points");
  const table = page.getByRole("grid", { name: "Points of Readings" });
  const row = table.getByRole("rowheader", { name: "Series 1#3" });
  await row.focus();
  await setField(page, "New value", "50");
  await page.getByRole("button", { name: "Correct value" }).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("Series 1#3: 50, edited");

  // Undo from the table (not a text field) goes through the app's one history, which holds
  // corrections and spec edits alike, and says which it undid (#528 review).
  await row.focus();
  await page.keyboard.press(`${mod}+z`);
  await expect(polite(page)).toHaveText(
    "Undid correction: Correct Series 1#3 to 50",
  );
  await expect(
    page.locator('[data-point="Series 1#3"][data-kind="edited"]'),
  ).toHaveCount(0);
  expect(await commands(page)).toContain("history_undo");

  await row.focus();
  await page.keyboard.press(mod === "Meta" ? "Meta+Shift+z" : "Control+y");
  await expect(polite(page)).toHaveText(
    "Redid correction: Correct Series 1#3 to 50",
  );
  await expect(
    page.locator('[data-point="Series 1#3"][data-kind="edited"]'),
  ).toHaveCount(1);
});

test("c02_t11_an_export_over_an_existing_file_asks_first_with_cancel_the_default", async ({
  page,
}) => {
  await run(page, "Points");
  await setField(page, "Export to", "C:/charts/existing.json");
  const exportButton = page.getByRole("button", { name: "Export" });
  await exportButton.focus();
  await page.keyboard.press("Enter");
  const ask = page.getByRole("alertdialog", {
    name: "existing.json already exists. Replace it?",
  });
  await expect(ask).toBeVisible();
  // Cancel is the default: Enter keeps the file, and nothing is exported.
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(ask).toHaveCount(0);
  await expect(polite(page)).not.toContainText("Corrections exported");
  // Asked again, Replace writes it.
  await exportButton.focus();
  await page.keyboard.press("Enter");
  await ask.getByRole("button", { name: "Replace" }).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "Corrections exported to existing.json.",
  );
});

test("c02_t11_the_points_palette_commands_move_the_focus_into_the_table", async ({
  page,
}) => {
  const table = page.getByRole("grid", { name: "Points of Readings" });
  await run(page, "Points");
  // No point is selected yet: the first row takes the focus, never the page.
  await expect(
    table.getByRole("rowheader", { name: "Series 1#0" }),
  ).toBeFocused();
  await run(page, "Next point of lowest confidence");
  await expect(
    table.getByRole("rowheader", { name: "Series 1#2" }),
  ).toBeFocused();
});
