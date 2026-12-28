// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The empty workspace in Chromium, WebKit and Firefox with the in-memory host (B02-T03):
// it is named, passes axe and has no focus trap.
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { tabThrough } from "./keyboard.ts";

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
});

test("the workspace is a named main region", async ({ page }) => {
  await expect(page.getByRole("main", { name: "Workspace" })).toBeVisible();
  await expect(
    page.getByRole("heading", { level: 1, name: "Workspace" }),
  ).toBeVisible();
});

test("a11y_31_the_workspace_has_no_serious_axe_violation", async ({ page }) => {
  expect(await seriousViolations(page)).toEqual([]);
});

test("b01_t07_the_empty_workspace_opens_with_focus_in_the_project_region", async ({
  page,
}) => {
  // 09 §7: no splash; the focus is in the project region (its tree once it holds one).
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          document.activeElement?.closest<HTMLElement>("[data-region]")?.dataset
            .region ?? null,
      ),
    )
    .toBe("project");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("f_308_the_focus_is_on_the_projects_name_not_on_the_whole_region", async ({
  page,
}) => {
  // 09 "Focus on start": the region's first control, else the project's name. The splitter at
  // its edge is the frame's, so it is neither (F-236). With the focus on the region itself,
  // NVDA read all of it, before the result of what was done (F-308).
  await page.setViewportSize({ width: 1457, height: 860 });
  await page.reload();
  const region = page.getByRole("navigation", { name: "Project" });
  const name = region.getByRole("heading", { name: "Untitled project" });
  await expect(name).toBeFocused();
  // A file opened from there gives the focus back to the name, too.
  // The app takes its Primary key from the user agent (KB-07; WebKit reports a Mac).
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+o`);
  const field = page.getByRole("textbox", { name: "File" });
  await expect(field).toBeFocused();
  await page.keyboard.insertText("C:/data/temps.csv");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(name).toBeFocused();
  // Now there is something to use, and F6 comes back to that, not to the name.
  await expect(
    region.getByRole("button", { name: "Show temps.csv" }),
  ).toBeVisible();
  for (let i = 0; i < 5; i++) await page.keyboard.press("F6");
  await expect(
    region.getByRole("button", { name: "Show temps.csv" }),
  ).toBeFocused();
});

test("a11y_05_the_workspace_has_no_focus_trap", async ({ page }) => {
  await tabThrough(page);
});
