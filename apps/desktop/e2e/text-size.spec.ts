// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The layout follows the text size (F-248; A11Y-25; WCAG 1.4.4, 1.4.10; design-language
// §4.3): at 100, 150 and 200 % text, in windows around each breakpoint, no field of the
// Inspector is cut off, nothing scrolls sideways, and F6 and Tab reach everything.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { faults, sideways } from "./faults.ts";
import { startOutsideRegions, tabThrough } from "./keyboard.ts";

const ORDER = ["top", "project", "workspace", "inspector", "status"];

const CASES = [
  { text: 100, width: 959, layout: "narrow" },
  { text: 100, width: 960, layout: "medium" },
  { text: 100, width: 1280, layout: "wide" },
  { text: 150, width: 959, layout: "narrow" },
  { text: 150, width: 960, layout: "narrow" },
  { text: 150, width: 1439, layout: "narrow" },
  { text: 150, width: 1440, layout: "medium" },
  { text: 150, width: 1920, layout: "wide" },
  { text: 200, width: 959, layout: "narrow" },
  { text: 200, width: 960, layout: "narrow" },
  { text: 200, width: 1280, layout: "narrow" },
  { text: 200, width: 1920, layout: "medium" },
  { text: 200, width: 2560, layout: "wide" },
] as const;

const frame = (page: Page) => page.locator("[data-layout]");

async function setText(page: Page, percent: number) {
  await page.evaluate(
    (size) => {
      document.documentElement.style.fontSize = size;
    },
    `${String(percent)}%`,
  );
}

const focusedRegion = (page: Page) =>
  page.evaluate(
    () =>
      document.activeElement?.closest<HTMLElement>("[data-region]")?.dataset
        .region ?? null,
  );

/** Shows the Inspector, in whichever way the layout has for it, and opens its sections. */
async function openInspector(page: Page) {
  const expand = page.getByRole("button", { name: "Expand Inspector" });
  const show = page
    .getByRole("banner")
    .getByRole("radio", { name: "Inspector" });
  if (await expand.isVisible()) {
    await expand.focus();
    await page.keyboard.press("Enter");
  } else if (await show.isVisible()) {
    await show.focus();
    await page.keyboard.press("Enter");
  }
  const closed = page
    .getByRole("complementary", { name: "Inspector" })
    .locator('button[aria-expanded="false"][slot="trigger"]');
  await expect(closed.first()).toBeVisible();
  for (let left = await closed.count(); left > 0; left--) {
    await closed.first().focus();
    await page.keyboard.press("Enter");
    await expect(closed).toHaveCount(left - 1);
  }
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 1000 });
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  });
});

async function start(page: Page, width: number, text: number) {
  await page.setViewportSize({ width, height: 800 });
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("application", { name: /^Chart explorer/ }),
  ).toBeVisible();
  await expect.poll(() => focusedRegion(page)).not.toBeNull();
  await setText(page, text);
}

for (const { text, width, layout } of CASES) {
  test(`a11y_25_the_inspector_is_whole_at_${String(text)}_percent_text_and_${String(width)}_px`, async ({
    page,
  }) => {
    test.slow();
    await start(page, width, text);
    await expect(frame(page)).toHaveAttribute("data-layout", layout);
    await startOutsideRegions(page);
    const seen: (string | null)[] = [];
    for (const key of ORDER.map(() => "F6")) {
      await page.keyboard.press(key);
      seen.push(await focusedRegion(page));
      await expect(page.locator(":focus")).toBeInViewport({ ratio: 0.9 });
    }
    expect(seen).toEqual(ORDER);

    await openInspector(page);
    const { count, found } = await faults(page, '[data-region="inspector"]');
    expect(count).toBeGreaterThan(12);
    expect.soft(found).toEqual([]);
    expect.soft(await sideways(page)).toEqual([]);
    // Throws if Tab does not reach something, or its focus does not show.
    await tabThrough(page);
  });
}

test("a11y_25_the_layout_follows_a_change_of_the_text_size_and_keeps_the_focus", async ({
  page,
}) => {
  await start(page, 1440, 100);
  await expect(frame(page)).toHaveAttribute("data-layout", "wide");
  await openInspector(page);
  const field = page
    .getByRole("complementary", { name: "Inspector" })
    .getByRole("spinbutton")
    .first();
  await field.focus();
  // Narrow shows the region that has the focus, and nothing moves in it.
  await setText(page, 200);
  await expect(frame(page)).toHaveAttribute("data-layout", "narrow");
  await expect(field).toBeFocused();
  await setText(page, 100);
  await expect(frame(page)).toHaveAttribute("data-layout", "wide");
  await expect(field).toBeFocused();
  // Medium makes it a rail: the focus goes to its one control, never to the page.
  await setText(page, 150);
  await expect(frame(page)).toHaveAttribute("data-layout", "medium");
  const expand = page.getByRole("button", { name: "Expand Inspector" });
  await expect(expand).toBeFocused();
  for (const [text, layout] of [
    [200, "narrow"],
    [150, "medium"],
    [100, "wide"],
  ] as const) {
    await setText(page, text);
    await expect(frame(page)).toHaveAttribute("data-layout", layout);
    await expect.poll(() => focusedRegion(page), layout).toBe("inspector");
  }
});

test("a11y_05_a_smaller_window_keeps_the_focus_in_its_region_and_the_plot_free", async ({
  page,
}) => {
  await start(page, 1440, 100);
  await expect.poll(() => focusedRegion(page)).toBe("project");
  await page.setViewportSize({ width: 1100, height: 800 });
  await expect(frame(page)).toHaveAttribute("data-layout", "medium");
  await expect(
    page.getByRole("button", { name: "Expand Project" }),
  ).toBeVisible();
  expect(await focusedRegion(page)).toBe("project");
  // No sheet lies over the workspace.
  await page.getByRole("tab", { name: "Table" }).click();
});

for (const [name, width, text] of [
  ["a_smaller_window", 800, 100],
  ["larger_text", 1440, 200],
] as const) {
  test(`b01_t07_the_start_focus_does_not_hide_the_workspace_from_${name}`, async ({
    page,
  }) => {
    await start(page, 1440, 100);
    // The start put the focus there; nobody has moved it.
    await expect.poll(() => focusedRegion(page)).toBe("project");
    await page.setViewportSize({ width, height: 800 });
    await setText(page, text);
    await expect(frame(page)).toHaveAttribute("data-layout", "narrow");
    await expect(page.getByRole("tab", { name: "Table" })).toBeVisible();
    await expect.poll(() => focusedRegion(page)).toBe("workspace");
  });
}

test("f_299_a_project_button_keeps_the_focus_when_the_window_gets_narrow", async ({
  page,
}) => {
  await start(page, 1280, 100);
  const button = page
    .getByRole("navigation", { name: "Project" })
    .getByRole("button", { name: "Close Readings" });
  await button.focus();
  await page.setViewportSize({ width: 640, height: 800 });
  await expect(frame(page)).toHaveAttribute("data-layout", "narrow");
  await expect(button).toBeFocused();
  await expect(button).toBeInViewport({ ratio: 0.99 });
});

test("a11y_05_a_region_gone_back_to_with_f6_is_the_one_that_narrow_shows", async ({
  page,
}) => {
  await start(page, 1440, 100);
  await expect.poll(() => focusedRegion(page)).toBe("project");
  await page.keyboard.press("F6");
  await page.keyboard.press("Shift+F6");
  await expect.poll(() => focusedRegion(page)).toBe("project");
  await page.setViewportSize({ width: 800, height: 800 });
  await expect(frame(page)).toHaveAttribute("data-layout", "narrow");
  await expect(page.getByRole("navigation", { name: "Project" })).toBeVisible();
  await expect.poll(() => focusedRegion(page)).toBe("project");
});

test("a11y_25_a_splitter_keeps_its_place_in_the_layout_as_the_text_grows", async ({
  page,
}) => {
  await start(page, 2560, 100);
  const splitter = page.getByRole("separator", { name: "Resize Inspector" });
  const width = async () =>
    (await page.getByRole("complementary", { name: "Inspector" }).boundingBox())
      ?.width;
  await expect(splitter).toHaveAttribute("aria-valuenow", "320");
  await splitter.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(splitter).toHaveAttribute("aria-valuenow", "328");
  await expect.poll(width).toBeCloseTo(328, 0);
  await setText(page, 200);
  await expect(splitter).toHaveAttribute("aria-valuenow", "656");
  await expect.poll(width).toBeCloseTo(656, 0);
  // A key moves it by the same number of pixels, and End goes to the largest width.
  await page.keyboard.press("ArrowLeft");
  await expect(splitter).toHaveAttribute("aria-valuenow", "664");
  await expect.poll(width).toBeCloseTo(664, 0);
  await page.keyboard.press("Home");
  await expect(splitter).toHaveAttribute("aria-valuenow", "560");
  await page.keyboard.press("End");
  await expect(splitter).toHaveAttribute("aria-valuenow", "960");
});

for (const [width, text, layout] of [
  [1280, 100, "wide"],
  [1000, 150, "narrow"],
  [640, 200, "narrow"],
  [1280, 200, "narrow"],
] as const) {
  test(`f_248_the_column_headings_are_whole_at_${String(text)}_percent_text_and_${String(width)}_px`, async ({
    page,
  }) => {
    await start(page, width, text);
    await expect(frame(page)).toHaveAttribute("data-layout", layout);
    if (layout === "narrow") {
      const show = page
        .getByRole("banner")
        .getByRole("radio", { name: "Workspace" });
      await show.focus();
      await page.keyboard.press("Enter");
    }
    await page.getByRole("tab", { name: "Table" }).focus();
    await page.keyboard.press("Enter");
    const grid = page.getByRole("grid", { name: "Rows of Readings" });
    const heading = grid.getByRole("columnheader");
    await expect(heading.first()).toBeVisible();
    await grid.getByRole("rowheader").first().focus();
    await page.keyboard.press("ArrowUp");
    for (const name of ["time (s)", "temperature (°C)", "Provenance"]) {
      await page.keyboard.press("ArrowRight");
      const at = heading.filter({ hasText: name });
      await expect(at).toBeFocused();
      await expect.poll(() => cutOff(page)).toEqual([]);
    }
  });
}

/** What the grid and the heading's own box leave out of the focused heading. */
const cutOff = (page: Page) =>
  page.evaluate(() => {
    const cell = document.activeElement;
    const grid = cell?.closest('[role="grid"]');
    if (!(cell instanceof HTMLElement) || !(grid instanceof HTMLElement)) {
      return ["no heading has the focus"];
    }
    const text = document.createRange();
    text.selectNodeContents(cell);
    const words = text.getBoundingClientRect();
    const own = cell.getBoundingClientRect();
    const view = grid.getBoundingClientRect();
    return [
      words.left < own.left - 0.5 && "left of its box",
      words.right > own.right + 0.5 && "right of its box",
      words.bottom > own.bottom + 0.5 && "below its box",
      own.left < view.left - 1 && "left of the grid",
      own.right > view.right + 1 && "right of the grid",
    ].filter((side) => side !== false);
  });
