// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The data table over a million rows (B04-T05; A11Y-03, A11Y-24, keyboard §5.6): headers in
// the accessibility tree, the true row number as the row header, paging across a window
// edge, whole-table jumps, "Go to row…" and sorting, each said in words.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

const TOTAL = 1_000_000;

/** The platform's Primary modifier as the app sees it (KB-07; WebKit reports a Mac). */
async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

const grid = (page: Page) =>
  page.getByRole("grid", { name: "Rows of Readings" });

const panel = (page: Page) => page.getByRole("tabpanel", { name: "Table" });

const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');

/** The focused cell's row header and column index. */
const focusedCell = (page: Page) =>
  page.evaluate(() => {
    const active = document.activeElement;
    const row = active?.closest('[role="row"]');
    return {
      row: row?.querySelector('[role="rowheader"]')?.textContent ?? null,
      column:
        active?.closest("[aria-colindex]")?.getAttribute("aria-colindex") ??
        null,
    };
  });

/**
 * Holds back the table's pages, or answers those held and later ones at once; or makes the
 * next one fail.
 */
const pages = (page: Page, method: "hold" | "release" | "failNext") =>
  page.evaluate((name) => {
    const mock = Reflect.get(window, "__SONARITHM_MOCK__") as Record<
      "hold" | "release" | "failNext",
      (command: string) => void
    >;
    mock[name]("table_page");
  }, method);

/** The log's lines that say which rows the table shows. */
const rangesSaid = (page: Page) =>
  page
    .locator('[role="log"]')
    .getByRole("listitem")
    .filter({ hasText: /^Rows / })
    .allTextContents();

test.beforeEach(async ({ page }) => {
  await page.addInitScript((rows) => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows });
  }, TOTAL);
  await page.goto("/e2e.html");
  await page.getByRole("tab", { name: "Table" }).click();
  await expect(grid(page)).toBeVisible();
});

test("a11y_03_the_table_has_its_headers_the_row_number_and_provenance", async ({
  page,
}) => {
  // One header at a time: `allTextContents` under a named grid can crash Firefox's page
  // (F-226).
  const headers = grid(page).getByRole("columnheader");
  const names: (string | null)[] = [];
  for (let i = 0; i < (await headers.count()); i++) {
    names.push(await headers.nth(i).textContent());
  }
  expect(names).toEqual(["Row", "time (s)", "temperature (°C)", "Provenance"]);
  await expect(grid(page).getByRole("rowheader").first()).toHaveText("1");
  await expect(
    panel(page).getByText("Rows 1 to 1,000 of 1,000,000", { exact: true }),
  ).toBeVisible();
  // Only the visible rows are in the DOM.
  expect(await grid(page).getByRole("row").count()).toBeLessThan(100);
  // Row 10 is estimated (mock-host.ts), in the words speech uses (A11Y-24).
  const tenth = grid(page)
    .getByRole("row")
    .filter({
      has: page.getByRole("rowheader", { name: "10", exact: true }),
    });
  await expect(tenth).toContainText(
    "estimated from a chart image, confidence 0.82",
  );
  await expect(grid(page).getByRole("row").nth(1)).toContainText("exact");
  expect(await seriousViolations(page)).toEqual([]);
});

test("b04_t05_go_to_row_then_page_across_a_window_edge", async ({ page }) => {
  await grid(page).getByRole("rowheader").first().focus();
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await page.keyboard.type("Go to row");
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Go to row" });
  await expect(dialog).toBeVisible();
  const field = dialog.getByRole("textbox", { name: "Row number" });
  await field.fill("1000");
  await page.keyboard.press("Enter");
  await expect(dialog).toBeHidden();
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,000", column: "1" });

  // Down from the window's last row loads the next window, in the same column.
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowDown");
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,001", column: "2" });
  await expect(
    panel(page).getByText("Rows 1,001 to 2,000 of 1,000,000", { exact: true }),
  ).toBeVisible();
  await expect(polite(page)).toHaveText("Rows 1,001 to 2,000 of 1,000,000");

  // And back up.
  await page.keyboard.press("ArrowUp");
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,000", column: "2" });
  await expect(polite(page)).toHaveText("Rows 1 to 1,000 of 1,000,000");
});

test("b04_t05_primary_end_and_home_reach_the_whole_table", async ({ page }) => {
  await grid(page).getByRole("rowheader").first().focus();
  const key = await primary(page);
  await page.keyboard.press(`${key}+End`);
  await expect
    .poll(() => focusedCell(page))
    .toEqual({
      row: "1,000,000",
      column: "4",
    });
  await expect(polite(page)).toHaveText(
    "Rows 999,001 to 1,000,000 of 1,000,000",
  );
  await page.keyboard.press(`${key}+Home`);
  await expect.poll(() => focusedCell(page)).toEqual({ row: "1", column: "1" });
  await expect(polite(page)).toHaveText("Rows 1 to 1,000 of 1,000,000");
});

test("b04_t05_f247_home_reaches_row_1_though_the_browser_scrolls_back_to_the_old_cell", async ({
  page,
}) => {
  const key = await primary(page);
  await grid(page).getByRole("rowheader").first().focus();
  // No cell may take the focus with a scroll of the browser's own: WebKit does it later.
  await page.evaluate(() => {
    const loose: string[] = [];
    Reflect.set(window, "__LOOSE__", loose);
    const focus = Object.getOwnPropertyDescriptor(
      HTMLElement.prototype,
      "focus",
    )?.value as (options?: FocusOptions) => void;
    HTMLElement.prototype.focus = function (options) {
      if (this.closest('[role="row"]') && options?.preventScroll !== true) {
        loose.push(this.textContent);
      }
      focus.call(this, options);
    };
  });
  await page.keyboard.press(`${key}+End`);
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,000,000", column: "4" });

  // What WebKit did: the first scroll to the top is taken back at once, to the element that
  // had the focus and now shows row 1,000.
  await page.evaluate(() => {
    const own = Object.getOwnPropertyDescriptor(Element.prototype, "scrollTop");
    if (own === undefined) return;
    let undone = false;
    Reflect.set(window, "__UNDONE__", () => undone);
    Object.defineProperty(Element.prototype, "scrollTop", {
      ...own,
      set(this: Element, to: number) {
        const from = own.get?.call(this) as number;
        own.set?.call(this, to);
        if (!undone && to === 0 && from > 0) {
          undone = true;
          own.set?.call(this, from);
        }
      },
    });
  });
  await page.keyboard.press(`${key}+Home`);
  await expect.poll(() => focusedCell(page)).toEqual({ row: "1", column: "1" });
  expect(
    await page.evaluate(() =>
      (Reflect.get(window, "__UNDONE__") as () => boolean)(),
    ),
  ).toBe(true);
  expect(
    await page.evaluate(() => Reflect.get(window, "__LOOSE__") as string[]),
  ).toEqual([]);
});

test("b04_t05_f247_home_pressed_before_end_has_loaded_wins", async ({
  page,
}) => {
  const table = (method: "hold" | "release") => pages(page, method);
  const key = await primary(page);
  await grid(page).getByRole("rowheader").first().focus();
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => focusedCell(page)).toEqual({ row: "1", column: "2" });

  // The last window is on its way when Home is pressed.
  await table("hold");
  await page.keyboard.press(`${key}+End`);
  await page.keyboard.press(`${key}+Home`);
  await table("release");
  await expect(polite(page)).toHaveText("Rows 1 to 1,000 of 1,000,000");
  await expect.poll(() => focusedCell(page)).toEqual({ row: "1", column: "1" });
  // The window that was given up is neither shown nor said.
  await expect(
    panel(page).getByText("Rows 1 to 1,000 of 1,000,000", { exact: true }),
  ).toBeVisible();
  await expect(
    page
      .getByRole("log", { name: "Announcements" })
      .getByRole("listitem")
      .filter({ hasText: "Rows 999,001" }),
  ).toHaveCount(0);

  // And the other way round, from the last window.
  await page.keyboard.press(`${key}+End`);
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,000,000", column: "4" });
  await table("hold");
  await page.keyboard.press(`${key}+Home`);
  await page.keyboard.press(`${key}+End`);
  await table("release");
  await expect(polite(page)).toHaveText(
    "Rows 999,001 to 1,000,000 of 1,000,000",
  );
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,000,000", column: "4" });
});

test("b04_t05_f247_keys_pressed_while_a_jump_loads_start_from_where_it_goes", async ({
  page,
}) => {
  const key = await primary(page);
  await grid(page).getByRole("rowheader").first().focus();
  // Every cell that takes the focus, as a screen reader would read it, and every range said.
  await page.evaluate(() => {
    const read: string[] = [];
    Reflect.set(window, "__READ__", read);
    document.addEventListener("focusin", (event) => {
      const cell = event.target as HTMLElement;
      const row = cell.closest('[role="row"]');
      read.push(
        `${row?.querySelector('[role="rowheader"]')?.textContent ?? "-"}:${cell.closest("[aria-colindex]")?.getAttribute("aria-colindex") ?? "-"}`,
      );
    });
    const region = document.querySelector(
      '[data-announcer] [aria-live="polite"]',
    );
    if (region !== null) {
      new MutationObserver(() => {
        if (region.textContent !== "") read.push(region.textContent);
      }).observe(region, {
        childList: true,
        characterData: true,
        subtree: true,
      });
    }
  });
  const read = async () => {
    // Long enough for a second one to be read, were there any.
    await page.waitForTimeout(500);
    return page.evaluate(() => {
      const all = Reflect.get(window, "__READ__") as string[];
      return all.splice(0).sort();
    });
  };
  /** What was read once a cell has the focus and the range has been said. */
  const landed = async () => {
    await expect
      .poll(() =>
        page.evaluate(() => {
          const all = Reflect.get(window, "__READ__") as string[];
          return [
            all.some((text) => /^[\d,]+:\d+$/.test(text)),
            all.some((text) => text.startsWith("Rows ")),
          ];
        }),
      )
      .toEqual([true, true]);
    return read();
  };
  /** Presses `keys` while the page the first one asks for is on its way. */
  const press = async (...keys: string[]) => {
    await pages(page, "hold");
    for (const name of keys) await page.keyboard.press(name);
    expect(await read()).toEqual([]);
    await pages(page, "release");
  };

  await press(`${key}+End`, "ArrowUp", "ArrowUp", "ArrowLeft");
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "999,998", column: "3" });
  expect(await landed()).toEqual([
    "999,998:3",
    "Rows 999,001 to 1,000,000 of 1,000,000",
  ]);

  // To the first window, and back over its edge before it has come: one window, once.
  await press(`${key}+Home`, "ArrowRight", `${key}+End`, `${key}+Home`, "End");
  await expect.poll(() => focusedCell(page)).toEqual({ row: "1", column: "4" });
  expect(await landed()).toEqual(["1:4", "Rows 1 to 1,000 of 1,000,000"]);

  // The arrows work as ever once it has landed.
  await page.keyboard.press("ArrowDown");
  await expect.poll(() => focusedCell(page)).toEqual({ row: "2", column: "4" });

  expect(await read()).toEqual(["2:4"]);

  // A page down from where the jump goes, not from the row still shown.
  await press(`${key}+End`, `${key}+Home`, "PageDown");
  const [cell, range, ...more] = await landed();
  expect(Number(cell?.split(":")[0])).toBeGreaterThan(5);
  expect(range).toBe("Rows 1 to 1,000 of 1,000,000");
  expect(more).toEqual([]);

  // Over the edge of a window and back, twice, before either has come.
  await page.keyboard.press(`${key}+Shift+P`);
  await page.keyboard.type("Go to row");
  await page.keyboard.press("Enter");
  await page
    .getByRole("dialog", { name: "Go to row" })
    .getByRole("textbox", { name: "Row number" })
    .fill("1000");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await focusedCell(page)).row).toBe("1,000");
  await landed();
  await press("ArrowDown", "ArrowUp", "ArrowDown", "ArrowDown");
  await expect.poll(async () => (await focusedCell(page)).row).toBe("1,002");
  expect(await landed()).toEqual([
    expect.stringMatching(/^1,002:/),
    "Rows 1,001 to 2,000 of 1,000,000",
  ]);
});

for (const [name, leave] of [
  ["tab", (page: Page) => page.keyboard.press("Tab")],
  ["f6", (page: Page) => page.keyboard.press("F6")],
  [
    "the_palette",
    async (page: Page) => page.keyboard.press(`${await primary(page)}+Shift+P`),
  ],
] as const) {
  test(`b04_t05_f247_a_jump_never_takes_the_focus_back_after_${name}`, async ({
    page,
  }) => {
    const key = await primary(page);
    await grid(page).getByRole("rowheader").first().focus();
    await pages(page, "hold");
    await page.keyboard.press(`${key}+End`);
    await leave(page);
    // The person is elsewhere now; every later move of the focus counts.
    await expect.poll(async () => (await focusedCell(page)).row).toBeNull();
    await page.evaluate(() => {
      Reflect.set(window, "__HERE__", document.activeElement);
    });
    await pages(page, "release");
    await expect(
      page.getByText("Rows 999,001 to 1,000,000 of 1,000,000").first(),
    ).toBeAttached();
    // Long enough for the frames in which a jump gives the focus.
    await page.waitForTimeout(700);
    expect(
      await page.evaluate(
        () => document.activeElement === Reflect.get(window, "__HERE__"),
      ),
    ).toBe(true);
    expect(await rangesSaid(page)).toEqual([]);
    await expect(polite(page)).not.toContainText("Rows ");
  });
}

test("b04_t05_f247_a_jump_lands_when_the_person_is_back_before_it", async ({
  page,
}) => {
  const key = await primary(page);
  await grid(page).getByRole("rowheader").first().focus();
  await pages(page, "hold");
  await page.keyboard.press(`${key}+End`);
  await page.keyboard.press("Tab");
  await expect.poll(async () => (await focusedCell(page)).row).toBeNull();
  await page.keyboard.press("Shift+Tab");
  await expect.poll(async () => (await focusedCell(page)).row).toBe("1");
  await pages(page, "release");
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,000,000", column: "4" });
  await expect(polite(page)).toHaveText(
    "Rows 999,001 to 1,000,000 of 1,000,000",
  );
});

test("b04_t05_f247_go_to_row_reaches_the_row_from_outside_the_table", async ({
  page,
}) => {
  await page.getByRole("tab", { name: "Table" }).focus();
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await page.keyboard.type("Go to row");
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Go to row" });
  await dialog.getByRole("textbox", { name: "Row number" }).fill("5000");
  await pages(page, "hold");
  await page.keyboard.press("Enter");
  await expect(dialog).toBeHidden();
  // The dialog gives the focus back to the tab before the rows are here.
  await expect(page.getByRole("tab", { name: "Table" })).toBeFocused();
  await pages(page, "release");
  await expect.poll(async () => (await focusedCell(page)).row).toBe("5,000");
  await expect(polite(page)).toHaveText("Rows 4,001 to 5,000 of 1,000,000");
});

test("b04_t05_f247_a_jump_whose_page_fails_leaves_the_person_where_they_were", async ({
  page,
}) => {
  const key = await primary(page);
  await grid(page).getByRole("rowheader").first().focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowDown");
  const at = { row: "2", column: "2" };
  await expect.poll(() => focusedCell(page)).toEqual(at);
  await pages(page, "hold");
  await pages(page, "failNext");
  await page.keyboard.press(`${key}+End`);
  await page.keyboard.press("ArrowUp");
  await pages(page, "release");
  await page.waitForTimeout(500);
  expect(await focusedCell(page)).toEqual(at);
  await expect(
    panel(page).getByText("Rows 1 to 1,000 of 1,000,000", { exact: true }),
  ).toBeVisible();
  expect(await rangesSaid(page)).toEqual([]);

  // The keys are the grid's again, from where the person is.
  await page.keyboard.press("ArrowDown");
  await expect.poll(() => focusedCell(page)).toEqual({ row: "3", column: "2" });
  // And the jump works when the rows can be read.
  await page.keyboard.press(`${key}+End`);
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,000,000", column: "4" });
});

test("b04_t05_enter_on_a_header_sorts_and_says_so", async ({ page }) => {
  const header = grid(page).getByRole("columnheader", { name: "time (s)" });
  await header.focus();
  await page.keyboard.press("Enter");
  await expect(header).toHaveAttribute("aria-sort", "ascending");
  await expect(polite(page)).toHaveText("Sorted by time (s), ascending");
  await page.keyboard.press("Enter");
  await expect(header).toHaveAttribute("aria-sort", "descending");
  await expect(polite(page)).toHaveText("Sorted by time (s), descending");
  // Sorting starts again at row 1; the mock reverses the order when descending.
  await expect(grid(page).getByRole("rowheader").first()).toHaveText("1");
  await expect(grid(page).getByRole("row").nth(1)).toContainText("99,999.9");
  // The UI said these itself, and they are in the history too (A11Y-24, #502); each sort
  // is kept (keyboard §9.1).
  const log = page
    .getByRole("log", { name: "Announcements" })
    .getByRole("listitem");
  await expect(log.filter({ hasText: /^Sorted by/ })).toHaveText([
    "Sorted by time (s), ascending",
    "Sorted by time (s), descending",
  ]);
});
