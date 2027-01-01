// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The data table over a million rows (B04-T05; A11Y-03, A11Y-24, keyboard §5.6): headers in
// the accessibility tree, the true row number as the row header, paging across a window
// edge, whole-table jumps, "Go to row…" and sorting, each said in words.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { inView as seen } from "./in-view.ts";
import { seeSystem } from "./platform.ts";
import { runCommand } from "./command-palette.ts";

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

/** Holds back the table's pages, or answers those held and later ones at once. */
const pages = (page: Page, method: "hold" | "release") =>
  page.evaluate((name) => {
    const mock = Reflect.get(window, "__SONARITHM_MOCK__") as Record<
      "hold" | "release",
      (command: string) => void
    >;
    mock[name]("table_page");
  }, method);

/** Makes the next `times` pages fail. */
const failPages = (page: Page, times = 1, code?: string) =>
  page.evaluate(
    ([count, name]) => {
      (
        Reflect.get(window, "__SONARITHM_MOCK__") as {
          fail(command: string, times: number, code?: string): void;
        }
      ).fail("table_page", count, name);
    },
    [times, code] as const,
  );

/** Every text the live regions hold from now on. */
async function spoken(page: Page): Promise<() => Promise<string[]>> {
  await page.evaluate(() => {
    const said: string[] = [];
    Reflect.set(window, "__SAID__", said);
    for (const region of document.querySelectorAll(
      "[data-announcer] [aria-live]",
    )) {
      new MutationObserver(() => {
        if (region.textContent !== "") said.push(region.textContent);
      }).observe(region, { childList: true, subtree: true });
    }
  });
  return () =>
    page.evaluate(() => [...(Reflect.get(window, "__SAID__") as string[])]);
}

const logLines = (page: Page, text: string) =>
  page
    .locator('[role="log"][aria-label="Announcements"]')
    .getByRole("listitem")
    .filter({ hasText: text });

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
  // One header at a time: `allTextContents` under a named grid crashed the page in
  // Playwright 1.65's Firefox (F-226).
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
  await runCommand(page, "Go to row");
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
  await runCommand(page, "Go to row");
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
  await runCommand(page, "Go to row");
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
  await failPages(page);
  await page.keyboard.press(`${key}+End`);
  await page.keyboard.press("ArrowUp");
  await pages(page, "release");
  await page.waitForTimeout(500);
  expect(await focusedCell(page)).toEqual(at);
  await expect(
    panel(page).getByText("Rows 1 to 1,000 of 1,000,000", { exact: true }),
  ).toBeVisible();
  expect(await rangesSaid(page)).toEqual([
    "Rows 999,001 to 1,000,000 could not be read. You are still on row 2.",
  ]);

  // The keys are the grid's again, from where the person is.
  await page.keyboard.press("ArrowDown");
  await expect.poll(() => focusedCell(page)).toEqual({ row: "3", column: "2" });
  // And the jump works when the rows can be read.
  await page.keyboard.press(`${key}+End`);
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,000,000", column: "4" });
});

const LAST_UNREAD =
  "Rows 999,001 to 1,000,000 could not be read. You are still on row 1.";

test("b04_t05_rows_that_cannot_be_read_are_said_once_per_press_with_speech_off_too", async ({
  page,
}) => {
  const key = await primary(page);
  const said = await spoken(page);
  await runCommand(page, "speech on or off");
  // On a slow machine it comes with the palette's count, in one text (08 §4).
  await expect
    .poll(async () => (await said()).join(" "))
    .toContain("Speech off");
  await grid(page).getByRole("rowheader").first().focus();

  await failPages(page, 2);
  for (const times of [1, 2]) {
    await page.keyboard.press(`${key}+End`);
    await expect(logLines(page, LAST_UNREAD)).toHaveCount(times);
    await expect
      .poll(async () => (await said()).filter((text) => text === LAST_UNREAD))
      .toHaveLength(times);
    expect(await focusedCell(page)).toEqual({ row: "1", column: "1" });
  }
  // On the page too, without the row, which the person may leave.
  const shown = panel(page).getByText(
    "Rows 999,001 to 1,000,000 could not be read.",
    { exact: true },
  );
  await expect(shown).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);

  // Pressing the key again retries.
  await page.keyboard.press(`${key}+End`);
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "1,000,000", column: "4" });
  await expect(shown).toHaveCount(0);
  // Never the app core's text, which can hold a path.
  await expect(page.getByText("C:/private")).toHaveCount(0);
  expect((await said()).join(" ")).not.toContain("C:/private");
});

test("b04_t05_a_held_key_says_once_that_rows_cannot_be_read", async ({
  page,
}) => {
  await grid(page).getByRole("rowheader").first().focus();
  await runCommand(page, "Go to row");
  await page
    .getByRole("dialog", { name: "Go to row" })
    .getByRole("textbox", { name: "Row number" })
    .fill("1000");
  await page.keyboard.press("Enter");
  const at = { row: "1,000", column: "1" };
  await expect.poll(() => focusedCell(page)).toEqual(at);
  await failPages(page, 100);
  const text =
    "Rows 1,001 to 2,000 could not be read. You are still on row 1,000.";
  await page.keyboard.down("ArrowDown");
  await expect(logLines(page, text)).toHaveCount(1);
  for (let i = 0; i < 5; i += 1) await page.keyboard.down("ArrowDown");
  await page.keyboard.up("ArrowDown");
  await page.waitForTimeout(300);
  await expect(logLines(page, text)).toHaveCount(1);
  expect(await focusedCell(page)).toEqual(at);
  // A new press is a new attempt.
  await page.keyboard.press("ArrowDown");
  await expect(logLines(page, text)).toHaveCount(2);
});

test("b04_t05_a_sort_that_cannot_be_read_keeps_the_order_and_says_why", async ({
  page,
}) => {
  const said = await spoken(page);
  const header = grid(page).getByRole("columnheader", { name: "time (s)" });
  await header.focus();
  await page.keyboard.press("Enter");
  await expect(header).toHaveAttribute("aria-sort", "ascending");
  await failPages(page, 2, "SNR-DATA-051");
  // No row is named: the person is on a header.
  const text =
    "Rows 1 to 1,000 could not be read. The column the rows are sorted by cannot be used.";
  for (const times of [1, 2]) {
    await page.keyboard.press("Enter");
    await expect(logLines(page, text)).toHaveCount(times);
    await expect(header).toHaveAttribute("aria-sort", "ascending");
    await expect(header).toBeFocused();
  }
  expect((await said()).join(" ")).not.toContain("descending");
  await page.keyboard.press("Enter");
  await expect(header).toHaveAttribute("aria-sort", "descending");
});

test("b04_t05_a_table_that_cannot_be_read_says_so_and_can_be_tried_again", async ({
  page,
}) => {
  const said = await spoken(page);
  await page.getByRole("tab", { name: "Plot" }).click();
  await expect(grid(page)).toHaveCount(0);
  await failPages(page, 100);
  const tab = page.getByRole("tab", { name: "Table" });
  await tab.click();
  const text = "The table could not be read.";
  const count = async () => (await said()).filter((s) => s === text).length;
  await expect(panel(page).getByText(text, { exact: true })).toBeVisible();
  await expect.poll(count).toBe(1);
  // The focus was not taken.
  await expect(tab).toBeFocused();
  expect(await seriousViolations(page)).toEqual([]);

  // It fails once more: the button keeps the focus, also while the rows are on their way.
  const again = panel(page).getByRole("button", { name: "Try again" });
  await again.focus();
  await pages(page, "hold");
  await page.keyboard.press("Enter");
  await expect(again).toBeFocused();
  await pages(page, "release");
  await expect.poll(count).toBe(2);
  await expect(logLines(page, text)).toHaveCount(2);
  await expect(again).toBeFocused();

  // Then it works, and the first cell has the focus the button had.
  await failPages(page, 0);
  await page.keyboard.press("Enter");
  await expect.poll(() => focusedCell(page)).toEqual({ row: "1", column: "1" });
  await expect(again).toHaveCount(0);
  await expect(polite(page)).toHaveText("Rows 1 to 1,000 of 1,000,000");
  await expect(page.getByText("C:/private")).toHaveCount(0);
  expect((await said()).join(" ")).not.toContain("C:/private");
});

test("b04_t05_another_dataset_that_cannot_be_read_never_shows_the_last_ones_rows_or_order", async ({
  page,
}) => {
  const header = grid(page).getByRole("columnheader", { name: "time (s)" });
  await header.focus();
  await page.keyboard.press("Enter");
  await expect(header).toHaveAttribute("aria-sort", "ascending");
  await failPages(page, 100);
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        drop(paths: string[]): void;
      }
    ).drop(["C:/work/temps.csv"]);
  });
  await page.getByRole("tab", { name: "Table" }).click();
  await expect(
    panel(page).getByText("The table could not be read.", { exact: true }),
  ).toBeVisible();
  await expect(page.getByRole("grid")).toHaveCount(0);

  await failPages(page, 0);
  await panel(page).getByRole("button", { name: "Try again" }).press("Enter");
  await expect.poll(() => focusedCell(page)).toEqual({ row: "1", column: "1" });
  // The other dataset's rows, in their own order.
  const next = page.getByRole("grid", { name: "Rows of temps.csv" });
  await expect(next).toBeVisible();
  await expect(next.locator('[aria-sort="ascending"]')).toHaveCount(0);
});

/** Where the focused cell is, and whether all of it is between the header and the edge. */
const inView = (page: Page) =>
  page.evaluate(() => {
    const cell = document.activeElement;
    const grid = cell?.closest('[role="grid"]');
    const header = grid?.querySelector('[role="columnheader"]');
    if (!cell || !grid || !header) return null;
    const at = cell.getBoundingClientRect();
    return (
      at.top >= header.getBoundingClientRect().bottom - 1 &&
      at.bottom <= grid.getBoundingClientRect().bottom + 1
    );
  });

for (const [system, rows] of [
  ["windows", 600],
  ["windows", 3000],
  ["mac", 600],
] as const) {
  test(`f_295_keys_that_the_browser_scrolls_with_keep_the_cell_in_view_${system}_${String(rows)}`, async ({
    page,
  }) => {
    await seeSystem(page, system);
    await page.addInitScript((count) => {
      Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: count });
    }, rows);
    await page.reload();
    await page.getByRole("tab", { name: "Table" }).click();
    await grid(page).getByRole("rowheader").first().focus();
    const key = system === "mac" ? "Meta" : "Control";
    const last = rows.toLocaleString("en-US");
    const steps: [string, string, string][] = [
      ["PageDown", "12", "1"],
      ["PageDown", "23", "1"],
      // Up to a row that the header, which stays in view, would cover.
      ["PageUp", "12", "1"],
      // Row 1 is out of view, and not on the page, when the key goes to it.
      ["PageUp", "1", "1"],
      ["PageDown", "12", "1"],
      ["End", "12", "4"],
      ["Home", "12", "1"],
      [`${key}+End`, last, "4"],
      [`${key}+Home`, "1", "1"],
    ];
    for (const [press, row, column] of steps) {
      await page.keyboard.press(press);
      await expect
        .poll(() => focusedCell(page), press)
        .toEqual({ row, column });
      // The browser's own scroll is a slow one, and comes after the focus.
      await page.waitForTimeout(400);
      await expect.poll(() => inView(page), press).toBe(true);
    }
    // Within the rows already shown, only the cell is read.
    if (rows > 1000) return;
    expect(await rangesSaid(page)).toEqual([]);
    // And no rows are read for it, so it cannot fail.
    await failPages(page);
    await page.keyboard.press(`${key}+End`);
    await expect
      .poll(() => focusedCell(page))
      .toEqual({ row: last, column: "4" });
    await expect(panel(page)).not.toContainText("could not be read");
  });
}

for (const rows of [600, 3000]) {
  test(`f_295_ctrl_end_after_a_click_is_seen_with_its_focus_ring_${String(rows)}`, async ({
    page,
  }) => {
    await seeSystem(page, "windows");
    await page.addInitScript((count) => {
      Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: count });
    }, rows);
    await page.reload();
    await page.getByRole("tab", { name: "Table" }).click();
    await grid(page).getByRole("gridcell").first().click();
    await expect.poll(async () => (await focusedCell(page)).row).toBe("1");
    await page.keyboard.press("Control+End");
    await expect
      .poll(async () => (await focusedCell(page)).row)
      .toBe(rows.toLocaleString("en-US"));
    await expect.poll(() => inView(page)).toBe(true);
    await expect(page.locator("[data-focus-visible]:focus")).toHaveCount(1);
  });
}

for (const when of ["before", "after"] as const) {
  test(`f_295_ctrl_end_stays_in_view_if_the_mouse_moves_just_${when}_the_focus`, async ({
    page,
  }) => {
    await seeSystem(page, "windows");
    // WebKit makes such a move itself when the rows change under a resting mouse.
    await page.addInitScript((moment) => {
      Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 3000 });
      let moved = false;
      // The table scrolls to the new rows, and a frame later a cell of them has the focus.
      window.addEventListener(
        moment === "before" ? "scroll" : "focusin",
        (event) => {
          const at = event.target instanceof Element ? event.target : null;
          const now =
            moment === "before"
              ? at?.getAttribute("role") === "grid"
              : at?.closest('[aria-rowindex="1001"]') != null;
          if (!now || moved) return;
          moved = true;
          document.body.dispatchEvent(
            new PointerEvent("pointermove", {
              bubbles: true,
              pointerType: "mouse",
            }),
          );
        },
        { capture: true },
      );
    }, when);
    await page.reload();
    await page.getByRole("tab", { name: "Table" }).click();
    await grid(page).getByRole("gridcell").first().click();
    await expect.poll(async () => (await focusedCell(page)).row).toBe("1");
    await page.keyboard.press("Control+End");
    await expect.poll(async () => (await focusedCell(page)).row).toBe("3,000");
    await page.waitForTimeout(400);
    await expect.poll(() => inView(page)).toBe(true);
    await expect(page.locator("[data-focus-visible]:focus")).toHaveCount(1);
  });
}

for (const [system, rows] of [
  ["windows", 600],
  ["mac", 600],
  ["windows", 3000],
  ["mac", 3000],
] as const) {
  test(`f_295_the_whole_table_keys_work_from_a_header_${system}_${String(rows)}`, async ({
    page,
  }) => {
    await seeSystem(page, system);
    await page.addInitScript((count) => {
      Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: count });
    }, rows);
    await page.reload();
    await page.getByRole("tab", { name: "Table" }).click();
    const key = system === "mac" ? "Meta" : "Control";
    const header = grid(page).getByRole("columnheader").nth(1);
    await expect(header).toBeVisible();
    for (const [press, row, column] of [
      ["End", rows.toLocaleString("en-US"), "4"],
      ["Home", "1", "1"],
    ] as const) {
      await header.focus();
      await page.keyboard.press(`${key}+${press}`);
      await expect
        .poll(() => focusedCell(page), press)
        .toEqual({ row, column });
      await expect.poll(() => inView(page), press).toBe(true);
    }
  });
}

test("f_295_cmd_home_works_in_a_wide_table_scrolled_sideways", async ({
  page,
}) => {
  await seeSystem(page, "mac");
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", {
      rows: 600,
      wide: true,
    });
  });
  await page.reload();
  await page.getByRole("tab", { name: "Table" }).click();
  await grid(page).getByRole("rowheader").first().focus();
  await page.keyboard.press("Meta+End");
  await expect
    .poll(() => focusedCell(page))
    .toEqual({ row: "600", column: "42" });
  // Other rows, with the first headers out of view.
  await grid(page).getByRole("columnheader", { name: "sensor 38" }).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText(/^Sorted by/);
  await page.keyboard.press("Meta+End");
  await expect.poll(async () => (await focusedCell(page)).column).toBe("42");
  await page.keyboard.press("Meta+Home");
  await expect.poll(() => focusedCell(page)).toEqual({ row: "1", column: "1" });
  await expect.poll(() => inView(page)).toBe(true);
});

for (const [width, height, size] of [
  [1280, 300, "100%"],
  [640, 260, "100%"],
  [1280, 420, "200%"],
] as const) {
  test(`f_295_a_jump_to_other_rows_is_seen_in_a_window_lower_than_the_table_${String(height)}`, async ({
    page,
  }) => {
    await seeSystem(page, "windows");
    await page.setViewportSize({ width, height });
    await page.reload();
    await page.addStyleTag({ content: `:root { font-size: ${size}; }` });
    await page.getByRole("tab", { name: "Table" }).click();
    await grid(page).getByRole("rowheader").first().focus();
    // Each goes to another window of rows, whose place in the grid is out of view.
    for (const [press, row] of [
      ["Control+End", "1,000,000"],
      ["Control+Home", "1"],
      ["Control+End", "1,000,000"],
    ] as const) {
      await page.keyboard.press(press);
      await expect
        .poll(async () => (await focusedCell(page)).row, press)
        .toBe(row);
      await expect.poll(() => seen(page), press).toBe(true);
    }
    await runCommand(page, "Go to row");
    await page
      .getByRole("dialog", { name: "Go to row" })
      .getByRole("textbox", { name: "Row number" })
      .fill("1996");
    await page.keyboard.press("Enter");
    await expect.poll(async () => (await focusedCell(page)).row).toBe("1,996");
    await expect.poll(() => seen(page)).toBe(true);
  });
}

test("wcag_1_4_4_the_rows_of_the_table_grow_with_the_text", async ({
  page,
}) => {
  /** The heights of the header's cell, of a cell, and from one row to the next. */
  const heights = () =>
    grid(page).evaluate((element) => {
      const box = (selector: string, at = 0) =>
        element.querySelectorAll(selector)[at]?.getBoundingClientRect();
      const [first, second] = [
        box('[role="rowheader"]'),
        box('[role="rowheader"]', 1),
      ];
      const heading = box('[role="columnheader"]');
      return {
        heading: heading?.height,
        cell: first?.height,
        fromHeading: (first?.top ?? 0) - (heading?.top ?? 0),
        toNext: (second?.top ?? 0) - (first?.top ?? 0),
      };
    });
  const even = (px: number) => ({
    heading: px,
    cell: px,
    fromHeading: px,
    toNext: px,
  });
  await expect.poll(heights).toEqual(even(24));
  const larger = await page.addStyleTag({
    content: ":root { font-size: 200%; }",
  });
  await expect.poll(heights).toEqual(even(48));
  expect(await seriousViolations(page)).toEqual([]);
  // And back, as the text size can change while the app is open.
  await larger.evaluate((style) => {
    (style as HTMLStyleElement).remove();
  });
  await expect.poll(heights).toEqual(even(24));
});

test("f_295_moving_along_the_headers_does_not_scroll_the_rows", async ({
  page,
}) => {
  const headers = grid(page).getByRole("columnheader");
  await grid(page).getByRole("rowheader").first().focus();
  await page.keyboard.press("PageDown");
  await page.keyboard.press("PageDown");
  await expect.poll(async () => (await focusedCell(page)).row).toBe("23");
  await headers.first().focus();
  // Once no scroll is on its way any more.
  await page.waitForTimeout(400);
  const top = () => grid(page).evaluate((element) => element.scrollTop);
  const before = await top();
  expect(before).toBeGreaterThan(0);
  for (const press of ["ArrowRight", "ArrowRight", "ArrowLeft", "End"]) {
    await page.keyboard.press(press);
    await page.waitForTimeout(200);
    await expect(page.locator('[role="columnheader"]:focus')).toHaveCount(1);
    expect(await top(), press).toBe(before);
  }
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

test("f_354_rows_can_be_clicked_after_the_clock_was_set_back", async ({
  page,
}) => {
  // As a time server does it. React Aria ends a scroll by the wall clock, and until then no
  // row takes the pointer.
  await page.addInitScript(() => {
    const real = Date.now.bind(Date);
    Reflect.set(window, "__SET_BACK__", 0);
    Date.now = () => real() - (Reflect.get(window, "__SET_BACK__") as number);
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 2500 });
  });
  await page.goto("/e2e.html");
  const tab = page.getByRole("tab", { name: "Table", exact: true });
  await tab.focus();
  await page.keyboard.press("Enter");
  const grid = page.getByRole("grid", { name: "Rows of Readings" });
  const cell = grid.getByRole("gridcell").first();
  await expect(cell).toBeVisible();
  /** Scrolls the table, and returns how far it went. */
  const scroll = (by: number) =>
    grid.evaluate((el, px) => {
      const before = el.scrollTop;
      el.scrollTop += px;
      return el.scrollTop - before;
    }, by);
  const pointer = () =>
    cell.evaluate((el) => getComputedStyle(el).pointerEvents);
  expect(await scroll(80)).not.toBe(0);
  await page.waitForTimeout(700);
  expect(await pointer()).toBe("auto");
  await page.evaluate(() => {
    Reflect.set(window, "__SET_BACK__", 5000);
  });
  expect(await scroll(40)).not.toBe(0);
  // React Aria has taken the pointer events away, and would not give them back.
  await expect.poll(pointer, { intervals: [20] }).toBe("none");
  await expect.poll(pointer, { timeout: 3000 }).toBe("auto");
});

test("f_330_what_is_there_is_shown_or_named_and_never_called_missing", async ({
  page,
}) => {
  await page.goto("/e2e.html");
  await page.keyboard.press(`${await primary(page)}+O`);
  const path = page.getByRole("dialog").getByRole("textbox", { name: "File" });
  await expect(path).toBeFocused();
  await page.keyboard.insertText("C:/data/orders.parquet");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.getByRole("tab", { name: "Table" }).press("Enter");
  const grid = page.getByRole("grid", { name: "Rows of orders.parquet" });
  for (const name of ["price (€)", "parts", "took (ms)"]) {
    await expect(
      grid.getByRole("columnheader", { name, exact: true }),
    ).toBeVisible();
  }
  const row = (index: number) =>
    grid.locator(`[role="row"][aria-rowindex="${String(index + 1)}"]`);
  // Every digit, in the locale's format.
  await expect(
    row(1).getByRole("gridcell", { name: "12,345,678,901,234,567,890.50" }),
  ).toBeVisible();
  await expect(
    row(1).getByRole("gridcell", { name: "list, not shown" }),
  ).toBeVisible();
  await expect(row(1).getByText("no value")).toHaveCount(0);
  // The second row has no price and no parts, and says so.
  await expect(
    row(2).getByRole("gridcell", { name: "no value", exact: true }),
  ).toHaveCount(2);
  await expect(
    row(3).getByRole("gridcell", { name: "0.05", exact: true }),
  ).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);
});
