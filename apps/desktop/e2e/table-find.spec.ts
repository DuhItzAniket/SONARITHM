// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Find in the table (Ctrl+F, Cmd+F, F3 and Shift+F3; keyboard §5.18): the whole table is
// searched in the order shown, the found cell takes the focus, and every outcome is said once.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

interface Mock {
  finds(): string[];
  hold(command: string): void;
  release(command: string): void;
  waiting(command: string): number;
}
interface Sent {
  readonly query: { readonly text: string; readonly number: string | null };
  readonly field: string | null;
  readonly from: { readonly row: number; readonly column: number } | null;
  readonly sort: unknown;
  readonly backward: boolean;
}

const mock = <T>(page: Page, method: keyof Mock, command?: string) =>
  page.evaluate(
    ([name, argument]) => {
      const host = Reflect.get(window, "__SONARITHM_MOCK__") as Record<
        string,
        (command?: string) => unknown
      >;
      return host[name]?.(argument) as T;
    },
    [method, command] as const,
  );
const sent = async (page: Page): Promise<Sent[]> =>
  (await mock<string[]>(page, "finds")).map((text) => JSON.parse(text) as Sent);

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

const dialog = (page: Page) =>
  page.getByRole("dialog", { name: "Find in the table" });
const field = (page: Page) =>
  dialog(page).getByRole("textbox", { name: "Find" });
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');

/** The focused cell: its row number as shown, its column and its text. */
const focused = (page: Page) =>
  page.evaluate(() => {
    const active = document.activeElement;
    const cell = active?.closest("[aria-colindex]");
    return [
      active?.closest('[role="row"]')?.querySelector('[role="rowheader"]')
        ?.textContent ?? null,
      cell?.getAttribute("aria-colindex") ?? null,
      cell?.textContent ?? null,
    ];
  });

/** Opens the Table tab with the focus on the first row's temperature, column 3. */
async function start(
  page: Page,
  dataset: { rows: number; wide?: boolean } = { rows: 50 },
): Promise<void> {
  await page.addInitScript((given) => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", given);
  }, dataset);
  await page.goto("/e2e.html");
  await page.getByRole("tab", { name: "Table" }).press("Enter");
  await page
    .locator('[role="row"][aria-rowindex="2"] [aria-colindex="3"]')
    .focus();
  expect(await focused(page)).toEqual(["1", "3", "15"]);
}

async function openFind(page: Page): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+F`);
  await expect(field(page)).toBeFocused();
}
async function find(page: Page, text: string): Promise<void> {
  await openFind(page);
  await page.keyboard.type(text);
  await page.keyboard.press("Enter");
}

// Temperatures go 15, 16, … 21 and again, so 16 is on rows 2, 9, 16 and so on.
test("find_goes_to_the_next_match_in_the_whole_table_and_f3_goes_on", async ({
  page,
}) => {
  await start(page, { rows: 3000 });
  await find(page, "16");
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(() => focused(page)).toEqual(["2", "3", "16"]);
  // 429 temperatures, and the time 16 on row 161.
  await expect(polite(page)).toHaveText("Match 1 of 430.");
  await page.keyboard.press("F3");
  await expect.poll(() => focused(page)).toEqual(["9", "3", "16"]);
  await expect(polite(page)).toHaveText("Match 2 of 430.");
  await page.keyboard.press("Shift+F3");
  await expect(polite(page)).toHaveText("Match 1 of 430.");
  // Back past the first one, into the last window of rows.
  await page.keyboard.press("Shift+F3");
  await expect(polite(page)).toHaveText(
    "Match 430 of 430, from the end again.",
  );
  await expect.poll(() => focused(page)).toEqual(["2,998", "3", "16"]);
  await expect(page.getByText("Rows 2,001 to 3,000 of 3,000")).toBeVisible();
  await page.keyboard.press("F3");
  await expect(polite(page)).toHaveText("Match 1 of 430, from the top again.");
  await expect.poll(() => focused(page)).toEqual(["2", "3", "16"]);
  // It started from the focused cell: row 0 of the data, the third column shown.
  expect((await sent(page))[0]).toMatchObject({
    query: { text: "16", number: "16" },
    field: null,
    from: { row: 0, column: 2 },
    backward: false,
  });
  // The history keeps the last match, not each of them (keyboard §9.1), and no range.
  const log = page.getByRole("log", { name: "Announcements" });
  await expect(log.getByText(/^Match /)).toHaveCount(1);
  await expect(log.getByText(/^Rows /)).toHaveCount(0);
});

test("find_nothing_keeps_the_dialog_and_says_so_each_time", async ({
  page,
}) => {
  await start(page);
  await openFind(page);
  await expect(field(page)).toHaveAccessibleDescription(
    "Text matches part of a cell. A number matches the whole value. Row numbers and provenance are not searched.",
  );
  const alert = dialog(page).getByRole("alert");
  await page.keyboard.press("Enter");
  await expect(alert).toHaveText("Type what to find first.");
  await page.keyboard.type("1");
  await expect(alert).toHaveCount(0);
  await dialog(page)
    .getByRole("button", { name: /Look in/ })
    .press("Enter");
  await page.getByRole("option", { name: "temperature (°C)" }).press("Enter");
  await field(page).focus();
  await page.keyboard.press("Enter");
  await expect(alert).toHaveText("No cell in temperature (°C) matches 1.");
  await alert.evaluate((element) => {
    element.setAttribute("data-first", "");
  });
  await page.keyboard.press("Enter");
  await expect(
    dialog(page).locator('[role="alert"]:not([data-first])'),
  ).toHaveText("No cell in temperature (°C) matches 1.");
  await expect(field(page)).toBeFocused();
  expect(await seriousViolations(page)).toEqual([]);
  await field(page).fill("x".repeat(257));
  await page.keyboard.press("Enter");
  await expect(alert).toHaveText(
    "This text is too long. Search for at most 256 characters.",
  );
  expect((await sent(page)).map((each) => each.field)).toEqual([
    "temperature",
    "temperature",
  ]);
  // Escape goes back to the cell; F3 there says it in words, with speech off too.
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(() => focused(page)).toEqual(["1", "3", "15"]);
  await page.keyboard.press("F3");
  await expect(polite(page)).toHaveText(
    "No cell in temperature (°C) matches 1.",
  );
  await expect.poll(() => focused(page)).toEqual(["1", "3", "15"]);
});

test("find_the_only_match_again_says_that_it_is_the_only_one", async ({
  page,
}) => {
  await start(page);
  await find(page, "4.9");
  await expect.poll(() => focused(page)).toEqual(["50", "2", "4.9"]);
  await expect(polite(page)).toHaveText("Match 1 of 1.");
  for (const key of ["F3", "Shift+F3"]) {
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowLeft");
    await page.keyboard.press(key);
    await expect(polite(page)).toHaveText("This is the only match.");
    await expect.poll(() => focused(page)).toEqual(["50", "2", "4.9"]);
  }
});

test("find_follows_the_order_the_table_is_sorted_in", async ({ page }) => {
  await start(page);
  const header = page.getByRole("columnheader", { name: /^time/ });
  await header.focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText("Sorted by time (s), ascending");
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText("Sorted by time (s), descending");
  // From a column heading: the search starts at the top.
  await find(page, "16");
  // Row 43 of the data, 4.3 s, is the seventh from the end.
  await expect(polite(page)).toHaveText("Match 1 of 7.");
  await expect.poll(() => focused(page)).toEqual(["7", "3", "16"]);
  expect((await sent(page))[0]).toMatchObject({
    from: null,
    sort: { field: "time", descending: true },
  });
});

test("find_a_cell_whose_column_is_out_of_view_focuses_the_cell", async ({
  page,
}) => {
  await start(page, { rows: 50, wide: true });
  await find(page, "35007");
  await expect.poll(() => focused(page)).toEqual(["8", "38", "35,007"]);
  await expect(polite(page)).toHaveText("Match 1 of 1.");
  await expect(page.locator('[role="gridcell"]:focus')).toBeInViewport({
    ratio: 1,
  });
});

test("find_in_a_wide_table_knows_the_cell_it_is_on", async ({ page }) => {
  await start(page, { rows: 3000, wide: true });
  await find(page, "40999");
  await expect(polite(page)).toHaveText("Match 1 of 1.");
  await expect.poll(() => focused(page)).toEqual(["3,000", "41", "40,999"]);
  await page.keyboard.press("F3");
  await expect(polite(page)).toHaveText("This is the only match.");
  await expect.poll(() => focused(page)).toEqual(["3,000", "41", "40,999"]);
  // The jumps between windows of rows reach a column out of view too.
  await page.keyboard.press(`${await primary(page)}+Home`);
  await expect.poll(() => focused(page)).toEqual(["1", "1", "1"]);
  await page.keyboard.press(`${await primary(page)}+End`);
  await expect
    .poll(async () => (await focused(page)).slice(0, 2))
    .toEqual(["3,000", "42"]);
});

test("find_is_dropped_when_the_table_is_sorted_meanwhile", async ({ page }) => {
  await start(page);
  await find(page, "16");
  await expect(polite(page)).toHaveText("Match 1 of 7.");
  await mock(page, "hold", "table_find");
  await page.keyboard.press("F3");
  await expect.poll(() => mock<number>(page, "waiting", "table_find")).toBe(1);
  const header = page.getByRole("columnheader", { name: /^time/ });
  await header.focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText("Sorted by time (s), ascending");
  await mock(page, "release", "table_find");
  await expect.poll(async () => (await sent(page)).length).toBe(2);
  await page.waitForTimeout(300);
  await expect(header).toBeFocused();
  await expect(polite(page)).toHaveText("Sorted by time (s), ascending");
});

test("find_from_the_dialog_drops_the_search_by_f3", async ({ page }) => {
  await start(page);
  await find(page, "16");
  await expect(polite(page)).toHaveText("Match 1 of 7.");
  await mock(page, "hold", "table_find");
  await page.keyboard.press("F3");
  await expect.poll(() => mock<number>(page, "waiting", "table_find")).toBe(1);
  await find(page, "18");
  await expect.poll(() => mock<number>(page, "waiting", "table_find")).toBe(2);
  await mock(page, "release", "table_find");
  await expect(polite(page)).toHaveText("Match 1 of 7.");
  await expect.poll(() => focused(page)).toEqual(["4", "3", "18"]);
  const log = page.getByRole("log", { name: "Announcements" });
  await expect(log.getByText("could not be searched")).toHaveCount(0);
});

test("find_again_works_in_other_data_and_after_another_tab", async ({
  page,
}) => {
  await start(page);
  await openFind(page);
  await page.keyboard.type("2");
  await dialog(page)
    .getByRole("button", { name: /Look in/ })
    .press("Enter");
  await page.getByRole("option", { name: "time (s)" }).press("Enter");
  await field(page).press("Enter");
  await expect(polite(page)).toHaveText("Match 1 of 1.");
  await page.getByRole("tab", { name: "Plot" }).press("Enter");
  await page.getByRole("tab", { name: "Table" }).press("Enter");
  // `days.csv` has a day and no time: its cells are all looked in.
  await page.keyboard.press(`${await primary(page)}+O`);
  const path = page.getByRole("dialog").getByRole("textbox", { name: "File" });
  await expect(path).toBeFocused();
  await page.keyboard.insertText("C:/data/days.csv");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  // The dialog has given the focus back.
  await expect(page.getByRole("tab", { name: "Table" })).toBeFocused();
  const cell = page.locator(
    '[role="grid"][aria-label="Rows of days.csv"] [role="row"][aria-rowindex="2"] [aria-colindex="2"]',
  );
  await cell.focus();
  await page.keyboard.press("F3");
  // Every day of 2026 has a 2 in it; the next one is on the second row.
  await expect(polite(page)).toHaveText("Match 2 of 12.");
  expect((await sent(page)).at(-1)?.field).toBeNull();
});

test("find_again_before_any_search_opens_the_dialog", async ({ page }) => {
  await start(page);
  await page.keyboard.press("F3");
  await expect(field(page)).toBeFocused();
  // The last search is there the next time, selected.
  await page.keyboard.type("17");
  await page.keyboard.press("Enter");
  await expect.poll(() => focused(page)).toEqual(["3", "3", "17"]);
  await openFind(page);
  await expect(field(page)).toHaveValue("17");
  await page.keyboard.type("18");
  await expect(field(page)).toHaveValue("18");
});

test("find_dropped_or_left_moves_nothing_and_one_runs_at_a_time", async ({
  page,
}) => {
  await start(page);
  await mock(page, "hold", "table_find");
  await find(page, "16");
  await expect.poll(() => mock<number>(page, "waiting", "table_find")).toBe(1);
  await page.keyboard.press("Enter");
  await expect(dialog(page).getByRole("status")).toHaveText("Searching…");
  expect(await mock<number>(page, "waiting", "table_find")).toBe(1);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(() => focused(page)).toEqual(["1", "3", "15"]);
  await mock(page, "release", "table_find");
  await expect.poll(async () => (await sent(page)).length).toBe(1);

  // F3 twice while the first is under way: one search.
  await mock(page, "hold", "table_find");
  await page.keyboard.press("F3");
  await page.keyboard.press("F3");
  await expect.poll(() => mock<number>(page, "waiting", "table_find")).toBe(1);
  // The person goes elsewhere: the answer does not take the focus from there.
  const plot = page.getByRole("tab", { name: "Table" });
  await plot.focus();
  await mock(page, "release", "table_find");
  await expect.poll(async () => (await sent(page)).length).toBe(2);
  await page.waitForTimeout(300);
  await expect(plot).toBeFocused();
  await expect(polite(page)).not.toContainText("Match");
});

test("find_again_goes_on_from_where_a_move_under_way_goes", async ({
  page,
}) => {
  await start(page, { rows: 3000 });
  await find(page, "16");
  await expect(polite(page)).toHaveText("Match 1 of 430.");
  // The last window is on its way when F3 is pressed.
  await mock(page, "hold", "table_page");
  await page.keyboard.press(`${await primary(page)}+End`);
  await page.keyboard.press("Shift+F3");
  await mock(page, "release", "table_page");
  await expect(polite(page)).toHaveText("Match 430 of 430.");
  await expect.poll(() => focused(page)).toEqual(["2,998", "3", "16"]);
});

// Chromium counts a table's rows in the order it is told, and never backwards: out of order,
// row 13 became "row 28" to NVDA (F-309).
test("f_309_the_rows_are_told_in_order_as_the_focus_jumps_and_scrolls", async ({
  page,
}) => {
  await start(page, { rows: 500 });
  await page.evaluate(() => {
    const seen: string[][] = [];
    Reflect.set(window, "seen", seen);
    const numbers = (rows: readonly (Element | null)[]) =>
      rows.map((row) => row?.getAttribute("aria-rowindex") ?? "?");
    document.addEventListener("focusin", ({ target }) => {
      if (!(target instanceof Element)) return;
      const body = target.closest('[role="rowgroup"]');
      if (body === null) return;
      // As the browser tells it: after the frame in which the focus came.
      requestAnimationFrame(() => {
        const owns = body.getAttribute("aria-owns");
        seen.push(
          numbers(
            owns === null
              ? [...body.querySelectorAll('[role="row"]')]
              : owns.split(" ").map((id) => document.getElementById(id)),
          ),
        );
      });
    });
  });
  await find(page, "16");
  await expect.poll(() => focused(page)).toEqual(["2", "3", "16"]);
  for (const row of ["9", "16", "23", "30"]) {
    await page.keyboard.press("F3");
    await expect.poll(() => focused(page)).toEqual([row, "3", "16"]);
  }
  await page.keyboard.press("Shift+F3");
  await expect.poll(() => focused(page)).toEqual(["23", "3", "16"]);
  // Up, past the first row shown, without waiting for the table to come to rest.
  for (let i = 0; i < 8; i++) await page.keyboard.press("ArrowUp");
  await expect.poll(async () => (await focused(page))[0]).toBe("15");
  const seen = await page.evaluate(
    () => Reflect.get(window, "seen") as string[][],
  );
  expect(seen.length).toBeGreaterThan(12);
  for (const rows of seen) {
    expect(rows).toEqual(rows.toSorted((a, b) => Number(a) - Number(b)));
  }
  // At rest the page itself is in order, and says nothing beside it.
  await expect(page.locator("[role=rowgroup][aria-owns]")).toHaveCount(0);
  expect(await seriousViolations(page)).toEqual([]);
});
