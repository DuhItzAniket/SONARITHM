// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The frame in the smallest windows (F-248; A11Y-05, A11Y-25; WCAG 1.4.4, 1.4.10, 2.4.7,
// 2.4.11): every enabled control can be seen, reached and clicked, with its focus shown, and
// the page's own scrolling takes no key or wheel from what is on it. The F6 order, the Tab
// walk and axe at the same sizes are in frame.spec.ts.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { faults, sideways } from "./faults.ts";

const SIZES = [
  // The smallest window the app allows, with the text at 200 %.
  { name: "640 x 480 px, 200 % text", width: 640, height: 480, text: "200%" },
  // What 400 % zoom leaves of a 1280 x 1024 px window.
  { name: "320 x 256 px", width: 320, height: 256, text: "100%" },
] as const;

interface Size {
  readonly width: number;
  readonly height: number;
  readonly text: string;
}

/** What the regions show: each needs its own controls to be reachable. */
const VIEWS = [
  { name: "no data", dataset: null, tabs: ["Spec"] },
  { name: "a dataset", dataset: { rows: 1000 }, tabs: ["Plot", "Table"] },
  {
    name: "a chart",
    dataset: { rows: 6, chart: true },
    tabs: ["Points", "Diagnostics", "Streams"],
  },
] as const;

async function start(page: Page, size: Size, dataset: object | null) {
  await page.addInitScript((given) => {
    if (given !== null) {
      Reflect.set(window, "__SONARITHM_MOCK_DATASET__", given);
      Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
    }
  }, dataset);
  await page.setViewportSize({ width: size.width, height: size.height });
  await page.goto("/e2e.html");
  // Every size is in rem, so this is what larger text does to the layout.
  await page.addStyleTag({ content: `:root { font-size: ${size.text}; }` });
  await expect(
    page.getByRole("main").getByRole("tab", { name: "Plot" }),
  ).toBeVisible();
  // The start has placed the focus (B01-T07).
  await expect
    .poll(() =>
      page.evaluate(
        () => document.activeElement?.closest("[data-region]") !== null,
      ),
    )
    .toBe(true);
}

/** Shows a tab with the keyboard, so that focus rings show from here on. */
async function openTab(page: Page, name: string) {
  const tab = page.getByRole("tab", { name, exact: true });
  await tab.focus();
  await page.keyboard.press("Enter");
  await expect(tab).toHaveAttribute("aria-selected", "true");
}

/** The platform's Primary modifier as the app sees it (KB-07; WebKit reports a Mac). */
async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/** Opens the command palette, and runs the command with this name if one is given. */
async function palette(page: Page, command?: string) {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  const shown = page.getByRole("dialog", { name: "Command palette" });
  await expect(shown).toBeVisible();
  if (command !== undefined) {
    await page.keyboard.type(command);
    await page.keyboard.press("Enter");
    await expect(shown).toBeHidden();
  }
  return shown;
}

/** What lies on top of an element, how all around it is scrolled, and what takes no pointer. */
const onTopOf = (shown: Locator) =>
  shown.evaluate((el) => {
    const nameOf = (e: Element | null) =>
      e === null
        ? "nothing"
        : `${e.tagName.toLowerCase()} ${e.getAttribute("role") ?? ""} "${(e.getAttribute("aria-label") ?? e.textContent).slice(0, 24)}"`;
    const { left, top, width, height } = el.getBoundingClientRect();
    const lines = [
      `cell ${nameOf(el)}: top ${top.toFixed(1)}, ${height.toFixed(1)} high, in a window of ${String(innerWidth)} by ${String(innerHeight)}`,
      ...[0.15, 0.5, 0.85].map((y) => {
        const [x, at] = [left + width / 2, top + height * y];
        const all = document.elementsFromPoint(x, at).slice(0, 4).map(nameOf);
        return `at ${String(y * 100)} %: ${all.join(" over ")}`;
      }),
    ];
    for (let e: Element | null = el; e !== null; e = e.parentElement) {
      const style = getComputedStyle(e);
      const box = e.getBoundingClientRect();
      const scrolls = e.scrollHeight > e.clientHeight + 1;
      if (!scrolls && style.pointerEvents !== "none") continue;
      lines.push(
        `${nameOf(e)}: pointer events ${style.pointerEvents}, top ${box.top.toFixed(1)}, bottom ${box.bottom.toFixed(1)}, scrolled to ${String(e.scrollTop)} of ${String(e.scrollHeight)}, ${String(e.clientHeight)} high`,
      );
    }
    return lines.join("\n  ");
  });

/** Where the page is scrolled to, once it is still (WebKit scrolls to a focus later). */
async function scrolled(page: Page): Promise<number> {
  await page.waitForTimeout(150);
  return page.evaluate(() => Math.round(scrollY));
}

for (const size of SIZES) {
  test.describe(size.name, () => {
    for (const view of VIEWS) {
      test(`a11y_25_every_control_is_seen_reached_and_clickable: ${view.name}`, async ({
        page,
      }) => {
        test.slow();
        await start(page, size, view.dataset);
        for (const tab of view.tabs) {
          await openTab(page, tab);
          if (tab === "Spec") {
            await expect(
              page.getByRole("textbox", { name: "Spec (JSON)" }),
            ).toBeVisible();
          }
          const { count, found } = await faults(page);
          expect(count).toBeGreaterThan(8);
          expect.soft(found, `${tab} tab`).toEqual([]);
          expect.soft(await sideways(page), `${tab} tab, sideways`).toEqual([]);
        }
        for (const region of ["Project", "Inspector"]) {
          const show = page
            .getByRole("banner")
            .getByRole("radio", { name: region });
          await show.focus();
          await page.keyboard.press("Enter");
          await expect(show).toBeChecked();
          const id = `[data-region="${region.toLowerCase()}"]`;
          if (region === "Inspector" && view.dataset !== null) {
            // Its sections are closed at first.
            const closed = page.locator(
              `${id} button[aria-expanded="false"][slot="trigger"]`,
            );
            for (let left = await closed.count(); left > 0; left--) {
              await closed.first().focus();
              await page.keyboard.press("Enter");
              await expect(closed).toHaveCount(left - 1);
            }
            expect((await faults(page, id)).count).toBeGreaterThan(12);
          }
          expect.soft((await faults(page)).found, region).toEqual([]);
          expect.soft(await sideways(page), `${region}, sideways`).toEqual([]);
        }
        // The mouse comes last: under a scrolling page it counts as used, and rings go.
        for (const region of ["Workspace", "Project", "Inspector"]) {
          const show = page
            .getByRole("banner")
            .getByRole("radio", { name: region });
          await show.click();
          await expect(show).toBeChecked();
        }
      });
    }

    test("a11y_05_keys_move_in_the_explorer_and_not_the_page", async ({
      page,
    }) => {
      await start(page, size, { rows: 1000 });
      const explorer = page.getByRole("application", {
        name: /^Chart explorer/,
      });
      await explorer.focus();
      const before = await scrolled(page);
      const workspace = () =>
        page.getByRole("main").evaluate((main) => main.scrollTop);
      const inside = await workspace();
      // The page can move both ways, so a key that scrolled it would show.
      expect(before).toBeGreaterThan(0);
      const place = await explorer.textContent();
      for (const key of [
        "ArrowRight",
        "ArrowDown",
        "ArrowUp",
        "PageDown",
        "PageUp",
        "End",
        "Home",
        // Not Space: it has no command in the explorer yet (keyboard §5.4), so it scrolls the
        // workspace as in any page.
      ]) {
        await page.keyboard.press(key);
        expect.soft(await scrolled(page), key).toBe(before);
        expect.soft(await workspace(), `${key}, workspace`).toBe(inside);
      }
      // The keys did reach the explorer.
      await expect(explorer).not.toHaveText(place ?? "");
    });

    test("a11y_05_the_cell_with_the_focus_stays_in_view_in_the_table", async ({
      page,
    }) => {
      test.slow();
      await start(page, size, { rows: 2500 });
      await openTab(page, "Table");
      const grid = page.getByRole("grid", { name: "Rows of Readings" });
      await grid.getByRole("gridcell").first().focus();
      const jump = await primary(page);
      const rowOf = () =>
        page.evaluate(
          () =>
            document.activeElement
              ?.closest("[aria-rowindex]")
              ?.getAttribute("aria-rowindex") ?? null,
        );
      const cell = grid.locator(":focus");
      // The grid can be higher than the window, so the workspace and the page follow the cell.
      const seen: (string | null)[] = [];
      for (const key of [
        "ArrowRight",
        ...Array.from({ length: 16 }, () => "ArrowDown"),
        ...Array.from({ length: 16 }, () => "ArrowUp"),
        "PageDown",
        "PageDown",
        "PageUp",
        "PageUp",
        `${jump}+End`,
        `${jump}+Home`,
      ]) {
        const before = await rowOf();
        await page.keyboard.press(key);
        if (key !== "ArrowRight") {
          await expect.poll(rowOf, key).not.toBe(before);
        }
        await page.waitForTimeout(150);
        await expect.soft(cell, key).toBeInViewport({ ratio: 0.99 });
        // On top too: the headings stay in view while the rows scroll. React Aria takes no
        // pointer events while a table scrolls, so a first answer can be wrong.
        const onTop = () =>
          cell.evaluate((el) => {
            const { left, top, width, height } = el.getBoundingClientRect();
            return [0.15, 0.5, 0.85].every((y) =>
              el.contains(
                document.elementFromPoint(left + width / 2, top + height * y),
              ),
            );
          });
        const until = Date.now() + 5000;
        while (!(await onTop()) && Date.now() < until) {
          await page.waitForTimeout(100);
        }
        if (!(await onTop())) {
          // Covered, or only without pointer events? The failure says which, and whether it ends.
          const now = await onTopOf(cell);
          await page.waitForTimeout(1500);
          expect(
            false,
            `${key}, on top, row ${String(await rowOf())}\n  ${now}\n1.5 s later\n  ${await onTopOf(cell)}`,
          ).toBe(true);
        }
        seen.push(await rowOf());
      }
      expect(seen.at(-1)).toBe(seen[0]);
    });

    test("a11y_05_a_dialog_holds_the_page_still", async ({ page }) => {
      await start(page, size, { rows: 1000 });
      await page.getByRole("application", { name: /^Chart explorer/ }).focus();
      const before = await scrolled(page);
      const shown = await palette(page);
      await shown.hover();
      await page.mouse.wheel(0, 4000);
      expect(await scrolled(page)).toBe(before);
      await page.keyboard.press("Escape");
      await expect(shown).toBeHidden();
      await expect(
        page.getByRole("application", { name: /^Chart explorer/ }),
      ).toBeFocused();
      expect(await scrolled(page)).toBe(before);
    });

    test("a11y_25_the_wheel_moves_the_page_over_the_plot", async ({ page }) => {
      await start(page, size, { rows: 1000 });
      const plot = page.getByRole("img", { name: /temperature/ });
      await plot.hover();
      await page.evaluate(() => {
        scrollTo(0, 0);
        document.querySelector("main")?.scrollTo(0, 1e6);
      });
      const main = await page.getByRole("main").boundingBox();
      const at = [size.width / 2, (main?.y ?? 0) + 24] as const;
      // The top bar can be higher than the window: then the page starts further down.
      await page.mouse.move(...at);
      const over = await plot.evaluate(
        (el, [x, y]) => el.contains(document.elementFromPoint(x, y)),
        at,
      );
      expect(over).toBe(true);
      await page.mouse.wheel(0, 200);
      await expect.poll(() => scrolled(page)).toBeGreaterThan(0);
    });

    test("a11y_05_every_control_of_a_long_dialog_is_seen", async ({ page }) => {
      test.slow();
      await start(page, size, null);
      await palette(page, "Preferences");
      await expect(
        page.getByRole("dialog", { name: "Preferences" }),
      ).toBeVisible();
      const { count, found } = await faults(page, '[role="dialog"]');
      expect(count).toBeGreaterThan(20);
      expect(found).toEqual([]);
    });

    test("a11y_05_a_menu_higher_than_the_window_scrolls_to_its_items", async ({
      page,
    }) => {
      await start(page, size, { rows: 1000 });
      const seen = async (what: string) => {
        const item = page.locator('[role="menuitem"]:focus');
        await expect(item, `${what}, the first item`).toBeVisible();
        for (const key of ["End", "Home", "ArrowDown", "End"]) {
          await page.keyboard.press(key);
          await expect
            .soft(item, `${what}, ${key}`)
            .toBeInViewport({ ratio: 0.99 });
        }
        await page.keyboard.press("Escape");
      };
      await page.getByRole("application", { name: /^Chart explorer/ }).focus();
      // WebKit is still scrolling to it.
      await scrolled(page);
      await page.keyboard.press("q");
      await expect(page.getByRole("menu")).toBeVisible();
      await seen("questions");
      await expect(page.getByRole("menu")).toBeHidden();
      // Closing it gives the focus back a frame later.
      await expect(
        page.getByRole("application", { name: /^Chart explorer/ }),
      ).toBeFocused();
      await page.getByRole("button", { name: "File", exact: true }).focus();
      await scrolled(page);
      await page.keyboard.press("Enter");
      await expect(page.getByRole("menu")).toBeVisible();
      await seen("File");
    });

    test("a11y_25_the_wheel_moves_the_rows_over_the_table", async ({
      page,
    }) => {
      await start(page, size, { rows: 1000 });
      await openTab(page, "Table");
      const grid = page.getByRole("grid", { name: "Rows of Readings" });
      await grid.getByRole("gridcell").first().focus();
      const at = await grid.getByRole("gridcell").first().boundingBox();
      expect(at).not.toBeNull();
      const before = await scrolled(page);
      await page.mouse.move((at?.x ?? 0) + 8, (at?.y ?? 0) + 8);
      await page.mouse.wheel(0, 600);
      // Row 1 leaves the view, because the rows moved and the page did not.
      await expect(grid.getByRole("gridcell").first()).not.toBeInViewport();
      expect(await scrolled(page)).toBe(before);
    });
  });
}

for (const size of [
  { width: 1280, height: 800 },
  { width: 640, height: 480 },
]) {
  test(`a11y_05_only_the_regions_scroll_with_ordinary_text: ${String(size.width)} px wide`, async ({
    page,
  }) => {
    test.slow();
    await start(page, { ...size, text: "100%" }, { rows: 6, chart: true });
    for (const tab of ["Plot", "Table", "Spec", "Points"]) {
      await openTab(page, tab);
      expect.soft((await faults(page)).found, `${tab} tab`).toEqual([]);
      const room = await page.evaluate(
        () => document.documentElement.scrollHeight - innerHeight,
      );
      expect.soft(room, `${tab} tab, the page scrolls`).toBeLessThanOrEqual(0);
    }
  });
}

test("a11y_05_the_ring_in_the_top_bar_is_whole_below", async ({ page }) => {
  // The bar's last row stands at its lower edge here, and what comes next could cover it.
  await start(page, { width: 800, height: 600, text: "100%" }, { rows: 1000 });
  const show = page.getByRole("banner").getByRole("radio", { name: "Project" });
  const box = await show.boundingBox();
  if (box === null) throw new Error("the button is not shown");
  // From the lower side of the ring, 2 px below the button.
  const below = () =>
    page.screenshot({
      clip: { x: box.x + 8, y: box.y + box.height + 2, width: 24, height: 2 },
    });
  const without = await below();
  await openTab(page, "Plot");
  await show.focus();
  await expect.poll(async () => (await below()).equals(without)).toBe(false);
});
