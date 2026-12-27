// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Numbers are kept as they are typed (F-351). React Aria's field keeps the three decimals it
// shows unless it is told otherwise, and changed data without a word: a corrected point of
// 0.0001234 became 0.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

const explorer = (page: Page) =>
  page.getByRole("application", { name: /^Chart explorer/ });

async function start(page: Page, compiled = false): Promise<void> {
  await page.addInitScript((score) => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 6, chart: true });
    if (score) Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  }, compiled);
  await page.goto("/e2e.html");
  await expect(explorer(page)).toBeVisible();
}

async function run(page: Page, name: string): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(name);
  await page.keyboard.press("Enter");
}

/** Types over what the field holds and leaves it. */
async function setField(page: Page, name: string, value: string) {
  const field = page.getByRole("textbox", { name, exact: true });
  await field.focus();
  await field.selectText();
  await page.keyboard.type(value);
  await page.keyboard.press("Tab");
}

const cell = (page: Page, text: string) =>
  page
    .getByRole("grid", { name: "Points of Readings" })
    .getByRole("gridcell", { name: text, exact: true });

test("f_351_a_corrected_and_an_added_point_keep_the_value_typed", async ({
  page,
}) => {
  await start(page);
  await run(page, "Points");
  await page
    .getByRole("grid", { name: "Points of Readings" })
    .getByRole("rowheader", { name: "Series 1#3" })
    .focus();
  await expect(
    page.locator('[data-point="Series 1#3"][data-selected]'),
  ).toHaveCount(1);
  await setField(page, "New value", "0.0001234");
  await expect(
    page.getByRole("textbox", { name: "New value", exact: true }),
  ).toHaveValue("0.0001234");
  await page.getByRole("button", { name: "Correct value" }).focus();
  await page.keyboard.press("Enter");
  await expect(cell(page, "0.0001234")).toBeVisible();

  await setField(page, "x", "7");
  await setField(page, "Value", "2.5e-6");
  await page.getByRole("button", { name: "Add point" }).focus();
  await page.keyboard.press("Enter");
  await expect(cell(page, "0.0000025")).toBeVisible();
});

test("f_351_an_anchor_keeps_the_value_typed", async ({ page }) => {
  await start(page);
  await run(page, "Open chart image");
  const file = page.getByRole("textbox", { name: "Chart image file" });
  await expect(file).toBeFocused();
  await page.keyboard.type("C:/charts/rain.png");
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Calibrate rain.png" });
  await expect(dialog).toBeVisible();
  await setField(page, "Value at the crosshair", "0.00012");
  await dialog
    .getByRole("button", { name: "Add anchor at the crosshair" })
    .focus();
  await page.keyboard.press("Enter");
  await expect(dialog.getByText(/^x1: .*, value 0\.00012$/)).toBeVisible();
});

test("f_351_find_a_value_looks_for_the_value_typed", async ({ page }) => {
  await start(page, true);
  await explorer(page).focus();
  await page.keyboard.press(`${await primary(page)}+F`);
  const dialog = page.getByRole("dialog", { name: "Find a value" });
  await expect(dialog.getByRole("textbox", { name: "Value" })).toBeFocused();
  await page.keyboard.type("0.00042");
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  const verbs = await page.evaluate(() =>
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as { navVerbs(): string[] }
    ).navVerbs(),
  );
  expect(verbs).toEqual([
    JSON.stringify({ verb: "findValue", value: 0.00042 }),
  ]);
});
