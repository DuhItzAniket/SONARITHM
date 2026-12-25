// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Chart import by keyboard alone (C01-T13; task T-16; ADR-0017 "Opening files", ADR-0033's
// amendment): open a chart, hear its summary, find it in the announcement history, reach
// the table with its provenance and the explorer with the chart's template. Only file
// names are said, never paths (rule 9).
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

const dialog = (page: Page) =>
  page.getByRole("dialog", { name: "Open a data or chart file" });

/** Opens "Open…" with Ctrl+O (Cmd+O) and types `path` into its field. */
async function typePath(page: Page, path: string): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+O`);
  await expect(dialog(page)).toBeVisible();
  const field = dialog(page).getByRole("textbox", { name: "File" });
  await expect(field).toBeFocused();
  await page.keyboard.type(path);
}

interface DropMock {
  drop(paths: string[]): void;
}

/** Every text a live region shows from now on, in order (it holds the latest). */
async function record(
  page: Page,
  live: "polite" | "assertive",
): Promise<() => Promise<string[]>> {
  await page.evaluate((which) => {
    const said: string[] = [];
    Reflect.set(window, `__said_${which}`, said);
    const region = document.querySelector(
      `[data-announcer] [aria-live="${which}"]`,
    );
    if (region === null) return;
    new MutationObserver(() => {
      const text = region.textContent;
      if (text !== "" && said.at(-1) !== text) said.push(text);
    }).observe(region, { childList: true, characterData: true, subtree: true });
  }, live);
  return () =>
    page.evaluate(
      (which) => [...(Reflect.get(window, `__said_${which}`) as string[])],
      live,
    );
}

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  // No dataset is open yet: the explorer appears with the first one.
  await expect(
    page.getByRole("heading", { name: "Workspace", level: 1 }),
  ).toBeVisible();
  // The Plot panel says so once the host is ready.
  await expect(
    page
      .getByRole("tabpanel", { name: "Plot" })
      .locator('[data-state="ready"]', { hasText: "No dataset is open." }),
  ).toBeVisible();
});

test("c01_t13_a_chart_opens_says_its_summary_and_reaches_table_and_explorer", async ({
  page,
  browserName,
}) => {
  await typePath(page, "C:/Users/someone/charts/rain.svg");
  await expectNoSeriousViolations(page, browserName);
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  // The app core says the summary, once; the history keeps it (A11Y-24).
  await expect(polite(page)).toContainText("36 points: 0 exact, 36 calibrated");
  await page.getByRole("tab", { name: "Announcements" }).focus();
  await page.keyboard.press("Enter");
  const log = page.getByRole("log", { name: "Announcements" });
  await expect(log).toContainText("36 points");
  await expect(log).not.toContainText("someone");
  // The chart's template is applied as one step and compiled.
  await expect.poll(() => commands(page)).toContain("spec_set");
  await expect.poll(() => commands(page)).toContain("compile");
  // The explorer is on the chart, and the table shows each value's provenance.
  const explorer = page.getByRole("application", {
    name: "Chart explorer, rain.svg",
  });
  await run(page, "Go to the chart explorer");
  await expect(explorer).toBeFocused();
  await page.getByRole("tab", { name: "Table", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("columnheader", { name: /^Provenance/ }),
  ).toBeVisible();
});

test("c01_t13_choose_opens_the_os_dialog_and_a_data_file_says_its_rows", async ({
  page,
}) => {
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_OPEN_PATH__", "C:/data/temps.csv");
  });
  await page.keyboard.press(`${await primary(page)}+O`);
  await dialog(page).getByRole("button", { name: "Choose…" }).focus();
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(polite(page)).toContainText("temps.csv opened: 3 rows.");
  expect(await commands(page)).not.toContain("spec_set");
});

test("c01_t13_a_project_a_chart_image_and_a_missing_file_are_refused_by_name", async ({
  page,
}) => {
  await typePath(page, "C:/work/study.sonarithm");
  await page.keyboard.press("Enter");
  await expect(dialog(page).getByRole("alert")).toHaveText(
    "Open projects from Project → Open.",
  );
  const field = dialog(page).getByRole("textbox", { name: "File" });
  await field.fill("C:/work/rain.png");
  await field.press("Enter");
  await expect(dialog(page).getByRole("alert")).toContainText(
    "Open chart image…",
  );
  await field.fill("C:/work/missing.csv");
  await field.press("Enter");
  await expect(dialog(page).getByRole("alert")).toHaveText(
    "`missing.csv` cannot be opened: it does not exist or cannot be read.",
  );
  expect(await commands(page)).toEqual(
    expect.arrayContaining(["dataset_open"]),
  );
  // Escape closes the dialog, and nothing opened.
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
});

test("c01_t13_a_drop_of_two_files_opens_the_first_and_says_only_one_opens", async ({
  page,
}) => {
  const said = await record(page, "assertive");
  await page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as DropMock).drop([
      "C:/Users/someone/rain-chart.json",
      "C:/Users/someone/temps.csv",
    ]);
  });
  // Said assertively, so the chart's summary (polite) cannot replace it unheard.
  await expect
    .poll(said)
    .toContain("Only one file opens at a time: rain-chart.json is opening.");
  await page.getByRole("tab", { name: "Announcements" }).focus();
  await page.keyboard.press("Enter");
  const log = page.getByRole("log", { name: "Announcements" });
  await expect(log).toContainText("36 points");
  await expect(page.locator("body")).not.toContainText("someone");
});

test("c01_t13_a_chart_opened_over_unapplied_spec_edits_keeps_them_and_says_so", async ({
  page,
}) => {
  const spec = page.getByRole("tab", { name: "Spec" });
  const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
  await spec.focus();
  await page.keyboard.press("Enter");
  await expect(editor).toBeVisible();
  await editor.focus();
  await page.keyboard.type("my draft");
  await expect(editor).toHaveText("my draft");

  // Ctrl+O works from the editor. The chart applies its own spec, an outside change to it.
  await typePath(page, "C:/Users/someone/charts/rain.svg");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(() => commands(page)).toContain("compile");

  // It is said, and kept in the history with the chart's summary.
  const kept =
    "The spec changed outside the editor. Your unapplied edits are kept.";
  await page.getByRole("tab", { name: "Announcements" }).focus();
  await page.keyboard.press("Enter");
  const log = page.getByRole("log", { name: "Announcements" });
  await expect(log).toContainText("36 points");
  await expect(log).toContainText(kept);

  // The draft is still there, and the chart's spec is one button away.
  await spec.focus();
  await page.keyboard.press("Enter");
  await expect(editor).toHaveText("my draft");
  const panel = page.getByRole("tabpanel", { name: "Spec" });
  await expect(panel.getByText(kept)).toBeVisible();
  await panel.getByRole("button", { name: "Load the current spec" }).focus();
  await page.keyboard.press("Enter");
  await expect(editor).toContainText('"kind": "dataset"');
});
