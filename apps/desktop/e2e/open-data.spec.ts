// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The open data in the Project region and in the save dialogs, by keyboard alone (B05-T09;
// F-300, F-301).
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

interface Mock {
  commands(): string[];
  specText(): string | null;
}

const mock = <K extends keyof Mock>(page: Page, name: K) =>
  page.evaluate(
    (key) =>
      (
        Reflect.get(window, "__SONARITHM_MOCK__") as Record<
          string,
          () => unknown
        >
      )[key]?.(),
    name,
  ) as Promise<ReturnType<Mock[K]>>;

const press = async (page: Page, key: string) => {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+${key}`);
};

const region = (page: Page) =>
  page.getByRole("navigation", { name: "Project" });
const items = (page: Page) =>
  region(page).getByRole("region", { name: "Open data" }).getByRole("listitem");
const show = (page: Page, name: string) =>
  region(page).getByRole("button", { name: `Show ${name}`, exact: true });
const close = (page: Page, name: string) =>
  region(page).getByRole("button", { name: `Close ${name}`, exact: true });
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
/**
 * `text` is the last thing said. The announcer joins it to a message that came just before
 * (F-233), so only the end is compared.
 */
async function said(page: Page, text: string): Promise<void> {
  await expect
    .poll(async () => ((await polite(page).textContent()) ?? "").endsWith(text))
    .toBe(true);
}
const question = (page: Page, title: string) =>
  page.getByRole("alertdialog", { name: title });

/** Focuses `control` and presses Enter. */
async function enter(page: Page, control: Locator): Promise<void> {
  await control.focus();
  await page.keyboard.press("Enter");
}

/**
 * Waits until a closed dialog has given the focus back. That is about a tenth of a second
 * later, and it would take the focus from a control that a test focuses before that, faster
 * than any person.
 */
const givenBack = (page: Page) =>
  expect
    .poll(() => page.evaluate(() => document.activeElement !== document.body))
    .toBe(true);

async function openFile(page: Page, path: string): Promise<void> {
  await givenBack(page);
  await press(page, "O");
  const field = page
    .getByRole("dialog", { name: "Open a project, data or chart file" })
    .getByRole("textbox", { name: "File" });
  await expect(field).toBeFocused();
  await page.keyboard.type(path);
  await page.keyboard.press("Enter");
  await expect(field).toHaveCount(0);
  await givenBack(page);
}

/** Makes a sound of the shown data with "Choose what to hear". */
async function choose(page: Page): Promise<void> {
  await press(page, "Shift+P");
  await page.keyboard.type("Choose what to hear");
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("button", { name: "Make the sound" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("Ready to play");
  await givenBack(page);
}

const saveAs = (page: Page) =>
  page.getByRole("dialog", { name: "Save the project as" });

/** Saves the project as `path`, typed, with the data included. */
async function saveTo(page: Page, path: string): Promise<void> {
  await press(page, "Shift+S");
  const field = saveAs(page).getByRole("textbox", { name: "File" });
  await field.fill(path);
  await field.press("Enter");
  await expect(saveAs(page)).toHaveCount(0);
  await givenBack(page);
}

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e.html");
  await expect(
    page
      .getByRole("tabpanel", { name: "Plot" })
      .locator('[data-state="ready"]', { hasText: "No dataset is open." }),
  ).toBeVisible();
});

test("f_300_every_open_file_is_listed_and_any_of_them_can_be_shown", async ({
  page,
}) => {
  await openFile(page, "C:/Users/someone/one/temps.csv");
  await expect(items(page)).toHaveCount(1);
  await openFile(page, "C:/Users/someone/rain.svg");
  await openFile(page, "C:/Users/someone/two/temps.csv");
  await expect(items(page)).toHaveCount(3);
  // The same name twice: told apart in the order they were opened, without a path.
  await expect(items(page).nth(0)).toContainText("temps.csv (1 of 2)");
  await expect(items(page).nth(1)).toContainText("36 rows.");
  // Two paragraphs: NVDA read two spans as one word, "rain.svg36 rows." (F-309).
  await expect(items(page).nth(1)).toMatchAriaSnapshot(`
    - listitem:
      - paragraph: rain.svg
      - paragraph: 36 rows.
  `);
  await expect(items(page).nth(2)).toContainText("temps.csv (2 of 2)");
  await expect(items(page).nth(2)).toContainText("Shown now.");
  await expect(page.locator("body")).not.toContainText("someone");

  const last = show(page, "temps.csv (2 of 2)");
  await expect(last).toHaveAttribute("aria-pressed", "true");
  const rain = show(page, "rain.svg");
  await expect(rain).toHaveAttribute("aria-pressed", "false");
  await enter(page, rain);
  // The focus stays, and the pressed state says it.
  await expect(rain).toBeFocused();
  await expect(rain).toHaveAttribute("aria-pressed", "true");
  await expect(last).toHaveAttribute("aria-pressed", "false");
  // Pressing it again keeps it shown.
  await page.keyboard.press("Enter");
  await expect(rain).toHaveAttribute("aria-pressed", "true");
  expect(await seriousViolations(page)).toEqual([]);
  // The workspace shows it, with the tab a chart has.
  await enter(page, page.getByRole("tab", { name: "Table" }));
  await expect(page.getByRole("tabpanel", { name: "Table" })).toContainText(
    "Rows 1 to 36 of 36",
  );
  await enter(page, page.getByRole("tab", { name: "Points" }));
  await enter(page, last);
  // Data has no points, so the Plot tab is there instead.
  await expect(page.getByRole("tab", { name: "Points" })).toHaveCount(0);
  await expect(page.getByRole("tabpanel", { name: "Plot" })).toBeVisible();
  await expect(last).toBeFocused();
});

test("f_300_closing_a_file_that_can_be_opened_again_asks_nothing", async ({
  page,
}) => {
  await openFile(page, "C:/data/a.csv");
  await openFile(page, "C:/data/b.csv");
  await openFile(page, "C:/data/c.csv");
  await expect(items(page)).toHaveCount(3);
  await enter(page, close(page, "b.csv"));
  await expect(items(page)).toHaveCount(2);
  await said(page, "b.csv closed.");
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  // The next item takes the focus: its Show, so a second Enter closes nothing.
  await expect(show(page, "c.csv")).toBeFocused();
  // The shown one is the last: the one before it is shown, and the focus goes there.
  await page.keyboard.press("Tab");
  await expect(close(page, "c.csv")).toBeFocused();
  await page.keyboard.press("Enter");
  await said(page, "c.csv closed. a.csv is shown now.");
  await expect(show(page, "a.csv")).toBeFocused();
  await expect(show(page, "a.csv")).toHaveAttribute("aria-pressed", "true");
  // With none left, the region's heading has it.
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(items(page)).toHaveCount(0);
  await expect(region(page)).toContainText("No dataset is open.");
  await expect(
    region(page).getByRole("heading", { name: "Untitled project" }),
  ).toBeFocused();
});

test("f_300_closing_the_data_the_spec_plays_asks_and_says_what_is_lost", async ({
  page,
}) => {
  await openFile(page, "C:/data/a.csv");
  await openFile(page, "C:/data/b.csv");
  await expect(items(page)).toHaveCount(2);
  await choose(page);
  await enter(page, close(page, "b.csv"));
  const ask = question(page, "Close b.csv?");
  await expect(ask).toContainText(
    "The spec plays this data. It cannot make the sound again without it.",
  );
  await expect(ask).toContainText("Undo does not bring it back.");
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);
  await expect(close(page, "b.csv")).toBeFocused();
  expect(await mock(page, "commands")).not.toContain("dataset_close");
  await page.keyboard.press("Enter");
  await enter(page, ask.getByRole("button", { name: "Close" }));
  await said(page, "b.csv closed. a.csv is shown now.");
  await expect(show(page, "a.csv")).toBeFocused();
});

test("f_300_closing_data_that_only_the_project_holds_asks", async ({
  page,
}) => {
  await openFile(page, "C:/work/Rainfall.sonarithm");
  await expect(items(page)).toHaveCount(1);
  await enter(page, close(page, "temps.csv"));
  const ask = question(page, "Close temps.csv?");
  await expect(ask).toContainText(
    "SONARITHM knows no file to open it from again.",
  );
  await expect(ask).toContainText("The project file keeps it until you save.");
  await enter(page, ask.getByRole("button", { name: "Close" }));
  await expect(items(page)).toHaveCount(0);
  await expect(
    region(page).getByRole("heading", { name: "Rainfall" }),
  ).toBeFocused();
});

test("f_300_save_as_names_the_data_and_offers_to_leave_out_what_is_not_used", async ({
  page,
}) => {
  await openFile(page, "C:/data/private.csv");
  await openFile(page, "C:/data/temps.csv");
  await expect(items(page)).toHaveCount(2);
  await choose(page);
  await press(page, "S");
  const include = saveAs(page).getByRole("radio", { name: "Include the data" });
  // The focus starts on the choice, whose description names the files.
  await expect(include).toBeFocused();
  await expect(include).toHaveAccessibleDescription(
    "Includes the data of: private.csv, temps.csv. Anyone you give the file to can read it. The spec does not use: private.csv.",
  );
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Tab");
  const leave = saveAs(page).getByRole("button", { name: "Close private.csv" });
  await expect(leave).toBeFocused();
  await expect(leave).toHaveAccessibleDescription(
    /leave out data that the spec does not use/,
  );
  await page.keyboard.press("Enter");
  await expect(leave).toHaveCount(0);
  await said(page, "private.csv closed.");
  await expect(include).toBeFocused();
  await expect(include).toHaveAccessibleDescription(
    "Includes the data of: temps.csv. Anyone you give the file to can read it.",
  );
  await saveAs(page)
    .getByRole("textbox", { name: "File" })
    .fill("C:/work/shared");
  await page.keyboard.press("Enter");
  await said(page, "shared.sonarithm saved.");
  await expect(items(page)).toHaveCount(1);
});

test("f_300_leaving_out_data_that_would_be_lost_asks_over_the_save_dialog", async ({
  page,
}) => {
  await openFile(page, "C:/work/Rainfall.sonarithm");
  await expect(items(page)).toHaveCount(1);
  await openFile(page, "C:/data/new.csv");
  await expect(items(page)).toHaveCount(2);
  await choose(page);
  await press(page, "Shift+S");
  await enter(
    page,
    saveAs(page).getByRole("button", { name: "Close temps.csv" }),
  );
  const ask = question(page, "Close temps.csv?");
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);
  // The save dialog is still there, with everything in it.
  await expect(
    saveAs(page).getByRole("button", { name: "Close temps.csv" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await enter(page, ask.getByRole("button", { name: "Close" }));
  await expect(
    saveAs(page).getByRole("radio", { name: "Include the data" }),
  ).toBeFocused();
});

test("f_301_a_plain_save_names_a_new_file_before_it_is_copied", async ({
  page,
}) => {
  await openFile(page, "C:/data/temps.csv");
  await choose(page);
  await saveTo(page, "C:/work/shared");
  await openFile(page, "C:/data/private.csv");
  await expect(items(page)).toHaveCount(2);
  await press(page, "S");
  const ask = page.getByRole("dialog", {
    name: "Include the new data in shared.sonarithm?",
  });
  const include = ask.getByRole("radio", { name: "Include the data" });
  await expect(include).toBeFocused();
  // Only what is new: temps.csv is in the file already.
  await expect(include).toHaveAccessibleDescription(
    "Includes the data of: private.csv. Anyone you give the file to can read it. The spec does not use: private.csv.",
  );
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);
  expect(await mock(page, "commands")).not.toContain("project_save");
  // Closed from the question, it stays out, and the rest is saved.
  await press(page, "S");
  await enter(page, ask.getByRole("button", { name: "Close private.csv" }));
  await expect(ask).toContainText("There is no new data any more.");
  await enter(page, ask.getByRole("button", { name: "Save" }));
  await said(page, "shared.sonarithm saved.");
  await expect(items(page)).toHaveCount(1);
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("f_301_a_plain_save_says_which_new_file_it_links_to", async ({ page }) => {
  await openFile(page, "C:/data/temps.csv");
  await choose(page);
  await press(page, "S");
  await expect(
    saveAs(page).getByRole("radio", { name: "Include the data" }),
  ).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(
    saveAs(page).getByRole("radio", { name: "Link to the data files" }),
  ).toHaveAccessibleDescription(/^Links to: temps\.csv\./);
  const field = saveAs(page).getByRole("textbox", { name: "File" });
  await field.fill("C:/work/shared");
  await field.press("Enter");
  await expect(saveAs(page)).toHaveCount(0);
  await openFile(page, "C:/data/more.csv");
  await expect(items(page)).toHaveCount(2);
  await press(page, "S");
  await said(page, "shared.sonarithm saved. It now links to: more.csv.");
});

test("f_300_with_speech_off_a_close_is_only_logged_but_a_failure_is_said", async ({
  page,
}) => {
  await openFile(page, "C:/data/a.csv");
  await openFile(page, "C:/data/b.csv");
  await expect(items(page)).toHaveCount(2);
  await press(page, "Shift+P");
  await page.keyboard.type("Speech");
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("Speech off");
  await enter(page, close(page, "a.csv"));
  await expect(items(page)).toHaveCount(1);
  await expect(
    page.getByRole("tabpanel", { name: "Announcements" }),
  ).toContainText("a.csv closed.");
  await expect(polite(page)).not.toContainText("closed");
  await expect(show(page, "b.csv")).toBeFocused();
  // Gone in the app core, but not here yet.
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as { forgetData(): void }
    ).forgetData();
  });
  await enter(page, close(page, "b.csv"));
  await expect(
    page.locator('[data-announcer] [aria-live="assertive"]'),
  ).toContainText("No open dataset has the ID");
  await expect(close(page, "b.csv")).toBeFocused();
});
