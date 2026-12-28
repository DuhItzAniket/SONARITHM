// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// A menu or list opened with a key does not react to a mouse that rests where it opens
// (A11Y-05). The browser tells the page of such a mouse as of one that enters.

import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    const set = (name: string, value: unknown) =>
      Reflect.set(window, `__SONARITHM_MOCK_${name}__`, value);
    set("DATASET", { rows: 50 });
    set("COMPILED", true);
    set("RECENT", ["storm.sonarithm", "tides.sonarithm"]);
  });
  await page.goto("/e2e.html");
  await expect(explorer(page)).toBeVisible();
});

const explorer = (page: Page) =>
  page.getByRole("application", { name: "Chart explorer, Readings" });
const file = (page: Page) => page.getByRole("button", { name: "File" });
const items = (page: Page) =>
  page.getByRole("menu", { name: "File" }).getByRole("menuitem");
const recent = (page: Page) =>
  page.getByRole("menuitem", { name: "Open recent" });
const submenu = (page: Page) => page.getByRole("menu", { name: "Open recent" });

/** The middle of `item`, which `open` shows. The menu or list is closed again. */
async function placeOf(
  page: Page,
  item: Locator,
  open: () => Promise<void>,
): Promise<{ readonly x: number; readonly y: number; readonly top: number }> {
  await open();
  await expect(item).toBeVisible();
  const box = await item.boundingBox();
  if (box === null) throw new Error("the item has no place");
  await page.keyboard.press("Escape");
  await expect(item).toHaveCount(0);
  return {
    x: box.x + box.width / 2,
    y: box.y + box.height / 2,
    top: box.y,
  };
}

const openFile = (page: Page) => async () => {
  await file(page).focus();
  await page.keyboard.press("Enter");
};

/** Longer than a hover takes to open a submenu, 200 ms, with WebKit's late word of it. */
const settle = (page: Page) => page.waitForTimeout(900);

test("a11y_05_a_submenu_stays_shut_over_a_resting_mouse_and_opens_when_it_moves", async ({
  page,
}) => {
  const at = await placeOf(page, recent(page), openFile(page));
  await page.mouse.move(at.x, at.y);
  await openFile(page)();
  await expect(items(page).first()).toBeFocused();
  await settle(page);
  await expect(submenu(page)).toHaveCount(0);
  await expect(items(page).first()).toBeFocused();
  // The keys go on from there.
  await page.keyboard.press("ArrowDown");
  await expect(items(page).nth(1)).toBeFocused();
  await settle(page);
  await expect(submenu(page)).toHaveCount(0);
  // A real move, within the item.
  await page.mouse.move(at.x + 2, at.y);
  await expect(submenu(page)).toBeVisible();
});

test("a11y_05_a_submenu_stays_shut_when_its_item_scrolls_under_a_resting_mouse", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 256 });
  const at = await placeOf(page, recent(page), openFile(page));
  // On the item above. End scrolls the menu, and "Open recent" comes under the mouse.
  await page.mouse.move(at.x, at.top - 8);
  await openFile(page)();
  await expect(items(page).first()).toBeFocused();
  await page.keyboard.press("End");
  await expect(items(page).last()).toBeFocused();
  await settle(page);
  const under = await page.evaluate(
    ([x, y]) =>
      document.elementFromPoint(x, y)?.closest('[role="menuitem"]')
        ?.textContent,
    [at.x, at.top - 8] as const,
  );
  expect(under).toBe("Open recent");
  await expect(submenu(page)).toHaveCount(0);
  await expect(items(page).last()).toBeFocused();
});

test("a_submenu_opens_for_the_mouse_and_for_the_keys_as_before", async ({
  page,
}) => {
  await file(page).click();
  await recent(page).hover();
  await expect(submenu(page)).toBeVisible();
  // Another item closes it.
  await items(page).first().hover();
  await expect(submenu(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(items(page)).toHaveCount(0);
  // With the menu opened by a key, the mouse opens it too, and so does a click.
  await openFile(page)();
  await recent(page).hover();
  await expect(submenu(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await expect(items(page)).toHaveCount(0);
  await openFile(page)();
  await expect(items(page).first()).toBeFocused();
  for (let i = 0; i < 2; i += 1) await page.keyboard.press("ArrowDown");
  await expect(recent(page)).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(submenu(page).getByRole("menuitem").first()).toBeFocused();
});

test("a_click_without_a_move_opens_the_submenu_under_a_resting_mouse", async ({
  page,
}) => {
  const at = await placeOf(page, recent(page), openFile(page));
  await page.mouse.move(at.x, at.y);
  await openFile(page)();
  await expect(items(page).first()).toBeFocused();
  await settle(page);
  await page.mouse.down();
  await page.mouse.up();
  await expect(submenu(page)).toBeVisible();
});

test("a11y_05_the_other_menus_and_a_select_keep_the_focus_over_a_resting_mouse", async ({
  page,
}) => {
  const speed = async () => {
    await page.getByRole("button", { name: /^Speed/ }).focus();
    await page.keyboard.press("Enter");
  };
  const query = async () => {
    await explorer(page).focus();
    await page.keyboard.press("q");
  };
  const checks: [string, () => Promise<void>, Locator][] = [
    ["speed", speed, page.getByRole("menuitemradio").last()],
    ["query", query, page.getByRole("menuitem").nth(3)],
  ];
  const check = async (
    name: string,
    open: () => Promise<void>,
    item: Locator,
  ) => {
    const at = await placeOf(page, item, open);
    await page.mouse.move(at.x, at.y);
    await open();
    await expect(item).toBeVisible();
    await settle(page);
    await expect(item, name).not.toBeFocused();
    await page.keyboard.press("Escape");
    await expect(item).toHaveCount(0);
    await page.mouse.move(0, 0);
  };
  for (const [name, open, item] of checks) await check(name, open, item);
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+Comma`);
  const theme = page
    .getByRole("dialog", { name: "Preferences" })
    .getByRole("button", { name: /Theme/ });
  await expect(theme).toBeEnabled();
  await check(
    "select",
    async () => {
      await theme.focus();
      await page.keyboard.press("Enter");
    },
    page.getByRole("option").last(),
  );
});
