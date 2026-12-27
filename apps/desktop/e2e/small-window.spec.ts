// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The frame in the smallest windows (F-248; A11Y-05, A11Y-25; WCAG 1.4.4, 1.4.10, 2.4.7,
// 2.4.11): every enabled control can be seen, reached and clicked, with its focus shown, and
// the page's own scrolling takes no key or wheel from what is on it. The F6 order, the Tab
// walk and axe at the same sizes are in frame.spec.ts.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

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

/**
 * Focuses every enabled control shown inside `scope`, first to last and then back, and says
 * what is wrong with each: outside what its regions and the window show, under something
 * else, or without a focus ring. The cells of a table have their own test: they are drawn
 * again while the focus moves.
 */
async function faults(page: Page, scope = "body") {
  // Firefox scrolls to a focused control only when next to nothing of it is in view. No
  // webview of the app is Firefox, so there the test scrolls the rest of the way.
  const helps = page.context().browser()?.browserType().name() === "firefox";
  return page.evaluate(
    async ({ scope, helps }) => {
      const inside = document.querySelector(scope);
      if (inside === null) throw new Error(`nothing matches ${scope}`);
      const controls = [
        ...inside.querySelectorAll<HTMLElement>(
          'button, input, textarea, select, a[href], [role="tab"], [role="textbox"], [role="application"]',
        ),
      ].filter(
        (el) =>
          !el.matches(":disabled") &&
          el.closest(
            '[inert], [hidden], [aria-hidden="true"], [data-announcer]',
          ) === null &&
          el.getClientRects().length > 0,
      );
      /** What the window and every scrolling part around an element leave to be seen. */
      const viewOf = (of: Element) => {
        const view = {
          left: 0,
          top: 0,
          right: innerWidth,
          bottom: innerHeight,
        };
        for (let up = of.parentElement; up !== null; up = up.parentElement) {
          if (
            getComputedStyle(up).overflow === "visible" ||
            up === document.documentElement ||
            up === document.body
          )
            continue;
          const box = up.getBoundingClientRect();
          const left = box.left + up.clientLeft;
          const top = box.top + up.clientTop;
          view.left = Math.max(view.left, left);
          view.top = Math.max(view.top, top);
          view.right = Math.min(view.right, left + up.clientWidth);
          view.bottom = Math.min(view.bottom, top + up.clientHeight);
        }
        return view;
      };
      const found = new Set<string>();
      /** What is wrong with a control that has just been given the focus. */
      const look = (el: HTMLElement) => {
        // A radio button or switch is hidden; its label is what is seen and clicked.
        // So is the input of a slider: its thumb is what is seen.
        const label =
          el instanceof HTMLInputElement ? el.closest("label") : null;
        const thumb = el.matches('[type="range"]')
          ? el.closest('[style*="clip"]')?.parentElement
          : null;
        const shown = label ?? thumb ?? el;
        const name = (
          el.getAttribute("aria-label") ?? shown.textContent
        ).trim();
        const wrong: string[] = [];
        const say = (what: string) =>
          wrong.push(
            `${el.closest("[data-region]")?.getAttribute("data-region") ?? "page"}: ${el.getAttribute("role") ?? el.tagName.toLowerCase()} "${name.slice(0, 40)}" ${what}`,
          );
        if (!el.contains(document.activeElement)) {
          say("does not take the focus");
          return wrong;
        }
        const view = viewOf(shown);
        const box = shown.getBoundingClientRect();
        const tall = box.height > view.bottom - view.top;
        const wide = box.width > view.right - view.left;
        const slack = 0.5;
        // Where a hidden input has the focus, the browser scrolls to that and not to its row.
        // WebKit then leaves a few pixels of the row out; the part with the ring is checked
        // in full below.
        const edge = shown === el ? slack : box.height / 4;
        if (
          (!wide &&
            (box.left < view.left - slack || box.right > view.right + slack)) ||
          (!tall &&
            (box.top < view.top - edge || box.bottom > view.bottom + edge))
        ) {
          say("is cut off");
        }
        // Nine points of it, or of the part that a window this small can show.
        const left = Math.max(box.left, view.left);
        const top = Math.max(box.top, view.top);
        const width = Math.min(box.right, view.right) - left;
        const height = Math.min(box.bottom, view.bottom) - top;
        const hits = [0.2, 0.5, 0.8].flatMap((x) =>
          [0.2, 0.5, 0.8].map((y) =>
            document.elementFromPoint(left + width * x, top + height * y),
          ),
        );
        if (
          width <= 0 ||
          height <= 0 ||
          !hits.every((at) => shown.contains(at))
        ) {
          say("is covered");
        }
        // The ring is on the control, on a part of it such as a switch's track, on the cell
        // that has the focus, or on the editor around the text.
        const ringed = [
          el.closest(".cm-editor"),
          shown,
          ...shown.querySelectorAll("*"),
        ].find((part) => {
          if (part === null) return false;
          const style = getComputedStyle(part);
          return style.outlineStyle !== "none" && style.outlineWidth !== "0px";
        });
        if (ringed === null || ringed === undefined) {
          say("shows no focus");
          return wrong;
        }
        const style = getComputedStyle(ringed);
        const reach =
          Number.parseFloat(style.outlineOffset) +
          Number.parseFloat(style.outlineWidth);
        const ring = ringed.getBoundingClientRect();
        const seen = viewOf(ringed);
        const cut = [
          ring.left - reach < seen.left - slack && "left",
          ring.right + reach > seen.right + slack && "right",
          ring.top - reach < seen.top - slack && "top",
          ring.bottom + reach > seen.bottom + slack && "bottom",
        ].filter((side) => side !== false);
        // The top bar's first row stands at the window's edge, where the ring's upper side has
        // no room. What is higher than its place cannot show both ends, but must show some.
        const atEdge =
          cut.join() === "top" &&
          scrollY === 0 &&
          el.closest('[data-region="top"]') !== null;
        // The editor's ring is around the text that has the focus, so the browser does not
        // scroll to it: three sides are enough there too.
        const around = cut.length === 1 && !shown.contains(ringed);
        const high = ring.height > seen.bottom - seen.top;
        const gone = ring.bottom <= seen.top || ring.top >= seen.bottom;
        if (gone || (cut.length > 0 && !atEdge && !around && !high)) {
          say(`has its ring cut off: ${cut.join(", ")}`);
        }
        return wrong;
      };
      for (const el of [...controls, ...controls.toReversed()]) {
        el.focus();
        // A group of controls first gives the focus to the one that had it last.
        if (!el.contains(document.activeElement)) el.focus();
        if (helps) document.activeElement?.scrollIntoView({ block: "nearest" });
        // A frame for the scrolling, and one for the ring.
        for (let i = 0; i < 2; i++) {
          await new Promise((done) => requestAnimationFrame(done));
        }
        let wrong = look(el);
        if (wrong.length > 0) {
          // WebKit can still be scrolling. What counts is the page once it is still.
          await new Promise((done) => setTimeout(done, 400));
          wrong = look(el);
        }
        for (const each of wrong) found.add(each);
      }
      return { count: controls.length, found: [...found] };
    },
    { scope, helps },
  );
}

/** The regions that are wider than their place, which would need scrolling sideways. */
const sideways = (page: Page) =>
  page.evaluate(() =>
    [
      document.documentElement,
      ...document.querySelectorAll<HTMLElement>(
        "[data-region], [data-region] > div",
      ),
    ]
      // The chart image of the Points tab is wider by its two borders, a pixel each.
      .filter((el) => el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 2)
      .map(
        (el) =>
          `${el.dataset.region ?? el.tagName} ${String(el.scrollWidth)} in ${String(el.clientWidth)}`,
      ),
  );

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
        await expect.poll(onTop, `${key}, on top`).toBe(true);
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
