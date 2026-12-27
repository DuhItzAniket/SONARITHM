// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// What is drawn over what (F-305; design-language §4.1 rule 4, §8): nothing of the frame
// covers a dialog, nor a side that opens over the workspace, and what stays in view while
// the rest scrolls is still on top of that.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

/** The platform's Primary modifier as the app sees it (KB-07; WebKit reports a Mac). */
async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

interface Start {
  readonly width: number;
  readonly height: number;
  readonly text?: string;
  readonly tab: string;
}

async function start(page: Page, { width, height, text, tab }: Start) {
  await page.addInitScript(
    (dataset) => {
      Reflect.set(window, "__SONARITHM_MOCK_DATASET__", dataset);
      Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
    },
    tab === "Points" ? { rows: 40, chart: true } : { rows: 1000 },
  );
  await page.setViewportSize({ width, height });
  await page.goto("/e2e.html");
  // Every size is in rem, so this is what larger text does to the layout.
  await page.addStyleTag({
    content: `:root { font-size: ${text ?? "100%"}; }`,
  });
  const shown = page.getByRole("main").getByRole("tab", { name: tab });
  await shown.click();
  await expect(shown).toHaveAttribute("aria-selected", "true");
  if (tab === "Table" || tab === "Points") {
    await expect(page.getByRole("columnheader").first()).toBeVisible();
  } else if (tab === "Spec") {
    await expect(
      page.getByRole("textbox", { name: "Spec (JSON)" }),
    ).toBeVisible();
  }
}

async function openPreferences(page: Page) {
  await page.keyboard.press(`${await primary(page)}+Comma`);
  const dialog = page.getByRole("dialog", { name: "Preferences" });
  await expect(
    dialog.getByRole("button", { name: /Output device/ }),
  ).toBeEnabled();
  return dialog;
}

/**
 * What is drawn over `element`, looked for at points all over the part of it that the window
 * shows. While a dialog is open React Aria makes the rest `inert`, and `elementFromPoint`
 * looks through what is inert, though a person sees it: so that is lifted while it looks.
 */
const drawnOver = (element: Locator) =>
  element.evaluate((shown) => {
    const inert = [...document.querySelectorAll("[inert]")];
    for (const each of inert) each.removeAttribute("inert");
    const all = document.createElement("style");
    all.textContent = "* { pointer-events: auto !important; }";
    document.head.append(all);
    const box = shown.getBoundingClientRect();
    const over = new Set<string>();
    let points = 0;
    // Clear of the border, whose corners are round.
    const edge = 4;
    const right = Math.min(box.right, innerWidth) - edge;
    const bottom = Math.min(box.bottom, innerHeight) - edge;
    for (let y = Math.max(box.top, 0) + edge; y < bottom; y += 4) {
      for (let x = Math.max(box.left, 0) + edge; x < right; x += 8) {
        points += 1;
        const at = document.elementFromPoint(x, y);
        if (at === null || shown.contains(at)) continue;
        const region = at.closest<HTMLElement>("[data-region]");
        const text = at.textContent.trim().slice(0, 30);
        over.add(`${region?.dataset.region ?? "page"}: "${text}"`);
      }
    }
    all.remove();
    for (const each of inert) each.setAttribute("inert", "");
    if (points === 0) throw new Error("nothing of it is in the window");
    return [...over];
  });

/** Scrolls the dialog until the middle of `control` is as far down as that of `cover`. */
async function bringUnder(control: Locator, cover: Locator) {
  const wanted = await cover.evaluate((element) => {
    const box = element.getBoundingClientRect();
    return box.top + box.height / 2;
  });
  const middle = () =>
    control.evaluate((element) => {
      const box = element.getBoundingClientRect();
      return box.top + box.height / 2;
    });
  const by = (await middle()) - wanted;
  await control.evaluate((element, distance) => {
    const dialog = element.closest("[data-modal-dialog]");
    if (dialog !== null) dialog.scrollTop += distance;
  }, by);
  // As near as whole pixels allow, or the control would not be where the fault was.
  expect(Math.abs((await middle()) - wanted)).toBeLessThan(2);
}

const COVERED = [
  {
    what: "the output level at 1280 x 720 px",
    start: { width: 1280, height: 720, tab: "Plot" },
    cover: (page: Page) =>
      page.getByRole("contentinfo").getByText("Output level", { exact: true }),
  },
  {
    what: "the table's header at 640 x 480 px, 200 % text",
    start: { width: 640, height: 480, text: "200%", tab: "Table" },
    cover: (page: Page) => page.getByRole("columnheader").first(),
  },
] as const;

for (const { what, start: at, cover } of COVERED) {
  test(`f_305_a_control_of_a_dialog_is_not_under: ${what}`, async ({
    page,
  }) => {
    await start(page, at);
    // The page behind the dialog has no roles: it is found by a mark from here on.
    await cover(page).evaluate((element) => {
      element.scrollIntoView({ block: "center" });
      element.setAttribute("data-cover", "");
    });
    const dialog = await openPreferences(page);
    const name = "Single-key commands in the chart explorer";
    const control = dialog.locator("label").filter({ hasText: name });
    await bringUnder(control, page.locator("[data-cover]"));
    expect(await drawnOver(control)).toEqual([]);
    await control.click();
    await expect(dialog.getByRole("switch", { name })).not.toBeChecked();
  });
}

for (const tab of ["Plot", "Table", "Points", "Spec"]) {
  test(`f_305_nothing_of_the_frame_is_drawn_over_a_dialog: ${tab}`, async ({
    page,
  }) => {
    await start(page, { width: 1280, height: 720, tab });
    expect(await drawnOver(await openPreferences(page))).toEqual([]);
    // The window behind it is covered too: the scrim is opaque (design-language §8).
    const scrim = page.locator("body > *").filter({
      has: page.locator("[data-modal-dialog]"),
    });
    expect(await drawnOver(scrim.locator("> *").first())).toEqual([]);
  });

  test(`f_305_a_side_over_the_workspace_is_whole_and_under_a_dialog: ${tab}`, async ({
    page,
  }) => {
    await start(page, { width: 1000, height: 720, tab });
    for (const name of ["Project", "Inspector"]) {
      await page.getByRole("button", { name: `Expand ${name}` }).click();
      const side = page.locator(`[data-region="${name.toLowerCase()}"]`);
      await expect(side).not.toHaveAttribute("data-collapsed");
      expect(await drawnOver(side), name).toEqual([]);
    }
    expect(await drawnOver(await openPreferences(page))).toEqual([]);
  });
}

test("f_305_a_dialog_a_list_and_help_are_each_over_what_opened_them", async ({
  page,
}) => {
  await start(page, { width: 1280, height: 720, tab: "Table" });
  await page.getByRole("banner").getByRole("button", { name: "File" }).click();
  expect(await drawnOver(page.getByRole("menu"))).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);
  const dialog = await openPreferences(page);
  await dialog.getByRole("button", { name: /Output device/ }).click();
  expect(await drawnOver(page.getByRole("listbox"))).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await page.keyboard.press("F1");
  const help = page.getByRole("dialog", { name: /^Help/ });
  await expect(help).toBeVisible();
  expect(await drawnOver(help)).toEqual([]);
});

test("f_305_what_stays_in_view_is_still_over_what_scrolls_under_it", async ({
  page,
}) => {
  await start(page, { width: 1280, height: 720, tab: "Table" });
  await page.getByRole("grid").evaluate((grid) => {
    grid.scrollTop = 205;
  });
  await expect(page.getByRole("row", { name: /^1\b/ })).toHaveCount(0);
  expect(await drawnOver(page.getByRole("columnheader").first())).toEqual([]);

  // Enough in the log to scroll the Status region: each press is said and logged.
  await page.setViewportSize({ width: 1280, height: 480 });
  const status = page.getByRole("contentinfo");
  await page.getByRole("tab", { name: "Plot" }).click();
  await page.getByRole("application", { name: /^Chart explorer/ }).focus();
  for (let press = 0; press < 12; press += 1) {
    const lines = await status.getByRole("listitem").count();
    await page.keyboard.press("t");
    await expect(status.getByRole("listitem")).not.toHaveCount(lines);
  }
  const line = status.locator("> *").first();
  const before = await line.boundingBox();
  await status.evaluate((region) => {
    region.scrollTop = 30;
  });
  expect(await status.evaluate((region) => region.scrollTop)).toBe(30);
  // It stays at the top of the region, with nothing of the log over it.
  const after = await line.boundingBox();
  expect((before?.y ?? 0) - (after?.y ?? 0)).toBeLessThan(10);
  expect(await drawnOver(line)).toEqual([]);
});
