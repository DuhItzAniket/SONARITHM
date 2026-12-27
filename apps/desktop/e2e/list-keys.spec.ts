// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Page Up, Page Down, Home and End in every list of the app (F-295; A11Y-05): the list moves
// the focus and scrolls to it, and the browser must not scroll for the same key too.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seeSystem } from "./platform.ts";

const POINTS = 60;

/** A spec with a wrong field in each of 40 tracks: a long list of problems. */
const SPEC = JSON.stringify(
  {
    specVersion: "0.1",
    data: { source: { kind: "dataset", id: "d1" } },
    tracks: Array.from({ length: 40 }, (_, i) => ({
      id: `t${String(i)}`,
      mark: "tone",
      channels: { pitch: { field: `none${String(i)}` } },
    })),
  },
  null,
  2,
);

test.beforeEach(async ({ page }) => {
  await page.addInitScript(
    ([points, spec]) => {
      const set = (name: string, value: unknown) =>
        Reflect.set(window, `__SONARITHM_MOCK_${name}__`, value);
      set("DATASET", { rows: 600, wide: true });
      set("POINTS", points);
      set("SPEC", spec);
      set(
        "RECENT",
        Array.from({ length: 10 }, (_, i) => `take ${String(i)}.sonarithm`),
      );
    },
    [POINTS, SPEC] as const,
  );
  await page.goto("/e2e.html");
  await expect(page.getByRole("tab", { name: "Plot" })).toBeVisible();
});

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

async function run(page: Page, command: string): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(command);
  await page.keyboard.press("Enter");
}

/**
 * Puts tall blocks before and after a list, as other sections of its region would: a second
 * scroll then takes the list out of view. In a list that is all there is, it shows less.
 */
const surround = (list: Locator) =>
  list.evaluate((element) => {
    for (const where of ["beforebegin", "afterend"] as const) {
      const block = document.createElement("div");
      block.style.cssText = "block-size: 2000px; flex: none";
      element.insertAdjacentElement(where, block);
    }
  });

/** Whether all of the focused item is inside the window and every region that scrolls. */
const inView = (page: Page) =>
  page.evaluate(() => {
    const item = document.activeElement;
    if (item === null) return false;
    const at = item.getBoundingClientRect();
    if (at.top < -1 || at.bottom > window.innerHeight + 1) return false;
    for (let p = item.parentElement; p !== null; p = p.parentElement) {
      if (getComputedStyle(p).overflowY === "visible") continue;
      const region = p.getBoundingClientRect();
      if (at.top < region.top - 1 || at.bottom > region.bottom + 1) {
        return false;
      }
    }
    return true;
  });

/** Presses the four keys and checks where the focus goes, and that it is seen. */
async function pressAll(
  page: Page,
  items: Locator,
  /** The item that Page Down goes to from the first one. */
  pageDown: number | "last" | null = "last",
): Promise<void> {
  // The last listener to hear the key says whether the browser may still act on it.
  await page.evaluate(() => {
    window.addEventListener(
      "keydown",
      (event) => {
        setTimeout(() => {
          Reflect.set(window, "__LEFT_TO_BROWSER__", !event.defaultPrevented);
        });
      },
      { capture: true },
    );
  });
  const first = items.first();
  const last = items.last();
  await first.focus();
  for (const [key, to] of [
    ["End", last],
    ["Home", first],
    ["PageDown", typeof pageDown === "number" ? items.nth(pageDown) : last],
    ["PageUp", first],
  ] as const) {
    if (key.startsWith("Page") && pageDown === null) continue;
    await page.keyboard.press(key);
    await expect(to, key).toBeFocused();
    // The browser's own scroll is a slow one, and comes after the focus.
    await page.waitForTimeout(400);
    await expect.poll(() => inView(page), key).toBe(true);
    expect(
      await page.evaluate(
        () => Reflect.get(window, "__LEFT_TO_BROWSER__") as unknown,
      ),
      key,
    ).toBe(false);
  }
}

test("f_295_the_critical_points", async ({ page }) => {
  await run(page, "New function");
  const dialog = page.getByRole("dialog", { name: "New function" });
  await expect(
    dialog.getByRole("textbox", { name: "Expression in x" }),
  ).toBeFocused();
  await page.keyboard.type("x^2");
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  const list = page.getByRole("grid", { name: "Critical points" });
  await expect(list.getByRole("row")).toHaveCount(POINTS + 4);
  await surround(list);
  await pressAll(page, list.getByRole("row"));
});

test("f_295_ctrl_end_after_a_click_is_seen_with_its_focus_ring", async ({
  page,
}) => {
  await seeSystem(page, "windows");
  await page.reload();
  await page.getByRole("tab", { name: "Spec" }).click();
  await page.getByRole("tab", { name: "Diagnostics" }).click();
  const list = page.getByRole("grid", { name: "Diagnostics" });
  const rows = list.getByRole("row");
  await expect.poll(() => rows.count()).toBeGreaterThanOrEqual(40);
  // As a click on a row does, without what it opens.
  await page.mouse.move(1, 1);
  await page.mouse.down();
  await page.mouse.up();
  await rows.first().evaluate((row: HTMLElement) => {
    row.focus();
  });
  await page.keyboard.press("Control+End");
  await expect(rows.last()).toBeFocused();
  await page.waitForTimeout(400);
  await expect.poll(() => inView(page)).toBe(true);
  await expect(rows.last()).toHaveAttribute("data-focus-visible", "true");
});

test("f_295_the_problems_of_a_spec", async ({ page }) => {
  await page.getByRole("tab", { name: "Spec" }).click();
  await page.getByRole("tab", { name: "Diagnostics" }).click();
  const list = page.getByRole("grid", { name: "Diagnostics" });
  await expect
    .poll(() => list.getByRole("row").count())
    .toBeGreaterThanOrEqual(40);
  await surround(list);
  await pressAll(page, list.getByRole("row"));
});

test("f_295_a_list_in_a_dialog", async ({ page }) => {
  await run(page, "Open a recent project");
  const list = page.getByRole("grid", { name: "Open a recent project" });
  await expect(list.getByRole("row")).toHaveCount(10);
  await surround(list);
  await pressAll(page, list.getByRole("row"));
});

test("f_295_the_options_of_a_select", async ({ page }) => {
  await page.getByRole("tab", { name: "Table" }).click();
  await page.getByRole("grid").first().getByRole("rowheader").first().focus();
  await page.keyboard.press(`${await primary(page)}+f`);
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("textbox")).toBeFocused();
  await dialog.getByRole("button", { name: /All fields/ }).focus();
  await page.keyboard.press("Enter");
  const list = page.getByRole("listbox");
  await expect(list.getByRole("option", { name: "All fields" })).toBeFocused();
  // The list scrolls by itself here, so a page is what it shows.
  await pressAll(page, list.getByRole("option"), 10);
});

test("f_295_a_menu_in_a_small_window_scrolls_to_the_focused_item", async ({
  page,
}) => {
  // 1280 x 1024 at 400 % (WCAG 1.4.10).
  await page.setViewportSize({ width: 320, height: 256 });
  await page.getByRole("button", { name: "File" }).focus();
  await page.keyboard.press("Enter");
  const items = page.getByRole("menu", { name: "File" }).getByRole("menuitem");
  await expect(items.first()).toBeFocused();
  await pressAll(page, items, null);
  // The arrows too.
  await page.keyboard.press("ArrowUp");
  await expect(items.last()).toBeFocused();
  await expect.poll(() => inView(page)).toBe(true);
});
