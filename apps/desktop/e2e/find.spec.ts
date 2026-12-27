// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Find in the focused region (Ctrl+F, Cmd+F; keyboard §5.18): it searches what the focused
// region can search, and says so where it cannot; in the main window it is never silent.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

interface Mock {
  navVerbs(): string[];
}

const verbs = async (page: Page) =>
  (
    await page.evaluateHandle(
      () => Reflect.get(window, "__SONARITHM_MOCK__") as Mock,
    )
  ).evaluate((mock) => mock.navVerbs());

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

const explorer = (page: Page) =>
  page.getByRole("application", { name: "Chart explorer, Readings" });
const tab = (page: Page, name: string) => page.getByRole("tab", { name });
const find = (page: Page) => page.getByRole("dialog", { name: "Find a value" });
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');

async function start(
  page: Page,
  given: { compiled?: boolean; rows?: number; chart?: boolean } = {},
): Promise<void> {
  const { compiled = true, rows = 50, chart = false } = given;
  await page.addInitScript(
    ([dataset, score]) => {
      Reflect.set(window, "__SONARITHM_MOCK_DATASET__", dataset);
      if (score) Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
    },
    [{ rows, chart }, compiled] as const,
  );
  await page.goto("/e2e.html");
  await expect(explorer(page)).toBeVisible();
}

/** Presses the key on `focused` and expects a refusal in words, with the focus unmoved. */
async function refused(page: Page, focused: Locator, text: string | RegExp) {
  await focused.focus();
  await page.keyboard.press(`${await primary(page)}+F`);
  await expect(polite(page)).toHaveText(text);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(focused).toBeFocused();
}

test("edit_find_searches_the_chart_from_anywhere_in_the_plot_tab", async ({
  page,
}) => {
  await start(page);
  const key = `${await primary(page)}+F`;
  const zoom = page.getByRole("button", { name: "Zoom in" });
  for (const from of [explorer(page), tab(page, "Plot"), zoom]) {
    await from.focus();
    await page.keyboard.press(key);
    const field = find(page).getByRole("textbox", { name: "Value" });
    await expect(field).toBeFocused();
    // The value found last is there and selected: typing replaces it.
    await page.keyboard.type("16");
    await page.keyboard.press("Enter");
    await expect(find(page)).toHaveCount(0);
    await expect(from).toBeFocused();
  }
  expect(await verbs(page)).toEqual(
    Array.from({ length: 3 }, () =>
      JSON.stringify({ verb: "findValue", value: 16 }),
    ),
  );
});

test("edit_find_starts_with_the_value_found_last_and_go_to_does_not", async ({
  page,
}) => {
  await start(page);
  const key = `${await primary(page)}+F`;
  await explorer(page).focus();
  const field = find(page).getByRole("textbox", { name: "Value" });
  const run = async (typed: string) => {
    await page.keyboard.press(key);
    await expect(field).toBeFocused();
    if (typed !== "") await page.keyboard.type(typed);
    await page.keyboard.press("Enter");
    await expect(find(page)).toHaveCount(0);
    await expect(explorer(page)).toBeFocused();
  };
  await run("16");
  // Enter alone goes on to the next point of that value; typing starts another search.
  await run("");
  await run("3");
  const sent = (value: number) => JSON.stringify({ verb: "findValue", value });
  expect(await verbs(page)).toEqual([sent(16), sent(16), sent(3)]);
  // A value of y is no x to go to.
  await page.keyboard.press("g");
  const goTo = page
    .getByRole("dialog", { name: "Go to an x value" })
    .getByRole("textbox");
  await expect(goTo).toBeFocused();
  await expect(goTo).toHaveValue("");
});

test("edit_find_an_empty_value_is_refused_in_words_each_time", async ({
  page,
}) => {
  await start(page);
  await explorer(page).focus();
  await page.keyboard.press(`${await primary(page)}+F`);
  const field = find(page).getByRole("textbox", { name: "Value" });
  await expect(field).toBeFocused();
  const alert = find(page).getByRole("alert");
  await expect(alert).toHaveCount(0);
  await page.keyboard.press("Enter");
  await expect(alert).toHaveText("Type a number first.");
  // A new alert for the second press, so it is said again.
  await alert.evaluate((element) => {
    element.setAttribute("data-first", "");
  });
  await page.keyboard.press("Enter");
  await expect(
    find(page).locator('[role="alert"]:not([data-first])'),
  ).toHaveText("Type a number first.");
  await expect(field).toBeFocused();
  expect(await seriousViolations(page)).toEqual([]);
  expect(await verbs(page)).toEqual([]);
  // The next time, the message is gone.
  await page.keyboard.press("Escape");
  await expect(explorer(page)).toBeFocused();
  await page.keyboard.press(`${await primary(page)}+F`);
  await expect(field).toBeFocused();
  await expect(alert).toHaveCount(0);
});

test("edit_find_in_the_spec_tab_opens_the_editors_search", async ({ page }) => {
  await start(page);
  await tab(page, "Spec").press("Enter");
  await expect(
    page.getByRole("textbox", { name: "Spec (JSON)" }),
  ).toBeVisible();
  await tab(page, "Spec").focus();
  await page.keyboard.press(`${await primary(page)}+F`);
  await expect(page.locator(".cm-search input[name=search]")).toBeFocused();
});

test("edit_find_says_where_it_cannot_search_and_leaves_the_focus", async ({
  page,
}) => {
  await start(page, { chart: true, rows: 6 });
  const nowhere =
    "There is nothing to search here. Find works in the Plot and Spec tabs.";
  await refused(
    page,
    page.getByRole("button", { name: "File", exact: true }),
    nowhere,
  );
  await refused(
    page,
    page.getByRole("button", { name: "Show Readings" }),
    nowhere,
  );
  await refused(page, tab(page, "Announcements"), nowhere);
  await tab(page, "Table").press("Enter");
  await refused(
    page,
    page.getByRole("gridcell").first(),
    /^Find does not work in the Table tab yet\. .*"Go to row…"/,
  );
  await tab(page, "Points").press("Enter");
  await refused(
    page,
    tab(page, "Points"),
    "Find does not work in the Points tab yet.",
  );
});

test("edit_find_with_nothing_to_find_says_why_before_it_asks_for_a_value", async ({
  page,
}) => {
  await start(page, { compiled: false });
  const why = "Nothing to explore yet. Choose what to hear first.";
  await refused(page, explorer(page), why);
  // It is the answer to a key, so it is said with speech off too (keyboard §5.5).
  await page.keyboard.press("t");
  await expect(polite(page)).toHaveText("Speech off");
  await refused(page, explorer(page), why);
  await refused(page, tab(page, "Plot"), why);
});

test("edit_find_without_data_does_not_point_to_a_command_that_is_not_there", async ({
  page,
}) => {
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
  await refused(
    page,
    tab(page, "Plot"),
    "Nothing to explore yet. Open a file first.",
  );
  await tab(page, "Table").press("Enter");
  await refused(page, tab(page, "Table"), "There are no rows to search.");
});
