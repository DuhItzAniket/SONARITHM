// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The application frame (B02-T06): landmarks, the F6 order at every breakpoint, keyboard
// splitters, collapsed regions in the cycle, and no focus trap (A11Y-05, A11Y-07, KB-05).
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { startOutsideRegions, tabThrough } from "./keyboard.ts";

const ORDER = ["top", "project", "workspace", "inspector", "status"];

const SIZES = [
  { name: "wide", layout: "wide", width: 1440, height: 900, text: "100%" },
  { name: "medium", layout: "medium", width: 1100, height: 800, text: "100%" },
  { name: "narrow", layout: "narrow", width: 800, height: 600, text: "100%" },
  // The page scrolls in these two (F-248): the smallest window with large text, and what
  // 400 % zoom leaves of a 1280 x 1024 px window.
  {
    name: "smallest, 200 % text",
    layout: "narrow",
    width: 640,
    height: 480,
    text: "200%",
  },
  { name: "320 px", layout: "narrow", width: 320, height: 256, text: "100%" },
] as const;

/** The region that holds the focus. */
function focusedRegion(page: Page): Promise<string | null> {
  return page.evaluate(
    () =>
      document.activeElement?.closest<HTMLElement>("[data-region]")?.dataset
        .region ?? null,
  );
}

/** The regions F6 (or Shift+F6) visits, starting outside every region. */
async function cycle(page: Page, key: "F6" | "Shift+F6"): Promise<string[]> {
  const seen: string[] = [];
  for (const press of ORDER.map(() => key)) {
    await page.keyboard.press(press);
    seen.push((await focusedRegion(page)) ?? "none");
    // What has the focus is in view, also where the page scrolls.
    await expect(page.locator(":focus")).toBeInViewport({ ratio: 0.9 });
  }
  return seen;
}

for (const size of SIZES) {
  test.describe(`${size.name} layout`, () => {
    test.beforeEach(async ({ page }) => {
      await page.setViewportSize({ width: size.width, height: size.height });
      await page.goto("/e2e.html");
      await page.addStyleTag({
        content: `:root { font-size: ${size.text}; }`,
      });
      await expect(
        page.getByRole("main").getByText("No dataset is open."),
      ).toBeVisible();
      await expect.poll(() => focusedRegion(page)).not.toBeNull();
      await startOutsideRegions(page);
    });

    test("a11y_07_the_regions_are_landmarks", async ({ page }) => {
      // Narrow shows one of Project, Workspace and Inspector; the others are hidden from
      // everyone until the region switcher or F6 shows them.
      const includeHidden = size.layout === "narrow";
      await expect(page.getByRole("banner")).toBeAttached();
      for (const [role, name] of [
        ["navigation", "Project"],
        ["main", "Workspace"],
        ["complementary", "Inspector"],
        ["contentinfo", "Status"],
      ] as const) {
        await expect(
          page.getByRole(role, { name, includeHidden }),
        ).toBeAttached();
      }
    });

    test("kb_05_f6_order_is_the_same_at_every_breakpoint", async ({ page }) => {
      expect(await cycle(page, "F6")).toEqual(ORDER);
      expect(await cycle(page, "Shift+F6")).toEqual([
        "inspector",
        "workspace",
        "project",
        "top",
        "status",
      ]);
    });

    test("a11y_05_no_focus_trap_and_focus_is_visible", async ({ page }) => {
      await tabThrough(page);
    });

    test("a11y_31_no_serious_axe_violation", async ({ page }) => {
      expect(await seriousViolations(page)).toEqual([]);
    });
  });
}

for (const size of SIZES.slice(-2)) {
  test(`a11y_05_f6_scrolls_to_its_region_by_itself: ${size.name}`, async ({
    page,
  }) => {
    // Browsers differ in how far they scroll for a focus: Firefox leaves a region where it is
    // when part of it is in view. Here none scrolls at all, so what is seen is the frame's.
    await page.addInitScript(() => {
      const focus = Object.getOwnPropertyDescriptor(
        HTMLElement.prototype,
        "focus",
      )?.value as (this: HTMLElement, options?: FocusOptions) => void;
      HTMLElement.prototype.focus = function (options) {
        focus.call(this, { ...options, preventScroll: true });
      };
    });
    await page.setViewportSize({ width: size.width, height: size.height });
    await page.goto("/e2e.html");
    await page.addStyleTag({ content: `:root { font-size: ${size.text}; }` });
    await expect.poll(() => focusedRegion(page)).not.toBeNull();
    await startOutsideRegions(page);
    // `cycle` looks at what has the focus after each press.
    expect(await cycle(page, "F6")).toEqual(ORDER);
    expect(await cycle(page, "Shift+F6")).toEqual([
      "inspector",
      "workspace",
      "project",
      "top",
      "status",
    ]);
  });
}

test("a11y_05_a_side_region_that_scrolls_shows_the_focus_ring_of_the_app", async ({
  page,
}) => {
  // Low enough for the open Inspector to scroll. Firefox makes its scrolling part a Tab stop;
  // here it is made one in every browser.
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 6 });
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  });
  await page.setViewportSize({ width: 1440, height: 600 });
  await page.goto("/e2e.html");
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  const mapping = inspector.getByRole("button", { name: /^Mapping/ });
  await mapping.focus();
  await page.keyboard.press("Enter");
  await expect(mapping).toHaveAttribute("aria-expanded", "true");
  const scrolls = inspector
    .getByRole("heading", { name: "Inspector" })
    .locator("xpath=..");
  await expect
    .poll(() => scrolls.evaluate((el) => el.scrollHeight - el.clientHeight))
    .toBeGreaterThan(0);
  await scrolls.evaluate((el) => {
    el.tabIndex = 0;
  });
  await mapping.focus();
  await page.keyboard.press("Shift+Tab");
  await expect(scrolls).toBeFocused();
  // Inside its edge, where the regions around it cannot cover it.
  await expect(scrolls).toHaveCSS("outline-style", "solid");
  await expect(scrolls).toHaveCSS("outline-width", "2px");
  await expect(scrolls).toHaveCSS("outline-offset", "-2px");
});

test("narrow: F6 into a hidden region shows it", async ({ page }) => {
  await page.setViewportSize({ width: 800, height: 600 });
  await page.goto("/e2e.html");
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  await expect(inspector).toBeHidden();
  await expect.poll(() => focusedRegion(page)).toBe("workspace");
  await startOutsideRegions(page);
  for (let i = 0; i < 4; i++) {
    await page.keyboard.press("F6");
  }
  await expect(inspector).toBeVisible();
  expect(await focusedRegion(page)).toBe("inspector");
});

test("wide: splitters resize by keyboard and Enter collapses into Expand", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/e2e.html");
  const project = page.getByRole("navigation", { name: "Project" });
  const splitter = page.getByRole("separator", { name: "Resize Project" });
  await expect.poll(() => focusedRegion(page)).toBe("project");
  await startOutsideRegions(page);
  await page.keyboard.press("F6");
  await page.keyboard.press("F6");
  // Tab from the project region's first stop reaches its splitter.
  while (!(await splitter.evaluate((el) => el === document.activeElement))) {
    await page.keyboard.press("Tab");
  }
  await expect(splitter).toHaveAttribute("aria-valuenow", "264");
  const before = (await project.boundingBox())?.width ?? 0;
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect(splitter).toHaveAttribute("aria-valuenow", "280");
  expect((await project.boundingBox())?.width ?? 0).toBeGreaterThan(before);
  await page.keyboard.press("Enter");
  const expand = page.getByRole("button", { name: "Expand Project" });
  await expect(expand).toBeFocused();
  // The collapsed region stays in the F6 cycle as its Expand control.
  await page.keyboard.press("F6");
  await page.keyboard.press("Shift+F6");
  await expect(expand).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(splitter).toBeAttached();
});

test("b05_t03_what_only_a_compile_finds_stays_listed_and_the_list_leaves_room", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_NOTES__", 30);
  });
  await page.goto("/e2e.html");
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("textbox", { name: "Spec (JSON)" }).focus();
  await page.keyboard.insertText('{"specVersion":"0.4","tracks":[]}');
  // WebKit reports a Mac here.
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(mac ? "Meta+Enter" : "Control+Enter");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toContainText("1 warning");
  // The pause after typing validates a text; a validation does not know this warning.
  await page.waitForTimeout(1500);
  await page.getByRole("tab", { name: "Diagnostics" }).focus();
  await page.keyboard.press("Enter");
  const row = page
    .getByRole("grid", { name: "Diagnostics" })
    .getByRole("row", { name: /SNR-APP-099/ });
  await expect(row).toHaveCount(1);
  // The list scrolls inside the Status region; the workspace keeps most of the window.
  const heights = await page.evaluate(() => ({
    window: window.innerHeight,
    page: document.documentElement.scrollHeight,
    workspace: document.querySelector("main")?.getBoundingClientRect().height,
  }));
  expect(heights.workspace).toBeGreaterThan(heights.window * 0.4);
  expect(heights.page).toBeLessThanOrEqual(heights.window);
  await page.keyboard.press("Tab");
  await page.keyboard.press("End");
  await expect(
    page.getByRole("grid", { name: "Diagnostics" }).getByRole("row").last(),
  ).toBeInViewport();
});

test("a11y_17_a_warning_the_app_core_says_is_heard_with_the_result_that_follows", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_NOTES__", 3);
  });
  await page.goto("/e2e.html");
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("textbox", { name: "Spec (JSON)" }).focus();
  await page.keyboard.insertText('{"specVersion":"0.4","tracks":[]}');
  // Everything the polite region is given, as a screen reader gets it.
  const polite = page.locator('[data-announcer] [aria-live="polite"]');
  await polite.evaluate((region) => {
    const heard: string[] = [];
    Reflect.set(window, "__HEARD__", heard);
    new MutationObserver(() => {
      if (region.textContent !== "") heard.push(region.textContent);
    }).observe(region, { childList: true, characterData: true, subtree: true });
  });
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(mac ? "Meta+Enter" : "Control+Enter");
  await expect(polite).toContainText("1 warning");
  const heard = await page.evaluate(
    () => Reflect.get(window, "__HEARD__") as string[],
  );
  // The app core's sentence and the UI's result are both heard, each once.
  const times = (words: string) => heard.join("\n").split(words).length - 1;
  expect(times("track t plays the mallet until then.")).toBe(1);
  expect(times("Spec applied.")).toBe(1);
});
