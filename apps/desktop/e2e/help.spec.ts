// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Help for the focused element (F1; KB-09, A11Y-30; keyboard §5.17): every place explains
// itself with its own keys, the focus comes back, and it opens over a dialog as well.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

interface Mock {
  cursorSets(): string[];
  settings(): { keymap: Record<string, string> };
}

const host = (page: Page) =>
  page.evaluateHandle(() => Reflect.get(window, "__SONARITHM_MOCK__") as Mock);

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

const help = (page: Page, place: string | RegExp = /^Help: /) =>
  page.getByRole("dialog", {
    name: typeof place === "string" ? `Help: ${place}` : place,
    exact: true,
  });
const explorer = (page: Page) =>
  page.getByRole("application", { name: "Chart explorer, Readings" });
const region = (page: Page, name: string) =>
  page.getByRole("navigation", { name });
const tab = (page: Page, name: string) => page.getByRole("tab", { name });

/** Every text the live regions hold from now on. */
async function spoken(page: Page): Promise<() => Promise<string[]>> {
  await page.evaluate(() => {
    const said: string[] = [];
    Reflect.set(window, "__SAID__", said);
    for (const element of document.querySelectorAll(
      "[data-announcer] [aria-live]",
    )) {
      new MutationObserver(() => {
        if (element.textContent !== "") said.push(element.textContent);
      }).observe(element, { childList: true, subtree: true });
    }
  });
  return () => page.evaluate(() => Reflect.get(window, "__SAID__") as string[]);
}

/** Opens the help of the focused element, checks it and closes it: the focus comes back. */
async function helpOf(
  page: Page,
  focused: Locator,
  place: string,
  has: readonly (string | RegExp)[],
): Promise<void> {
  await expect(focused).toBeFocused();
  await page.keyboard.press("F1");
  const shown = help(page, place);
  await expect(shown).toBeVisible();
  // It is read from its top, so the focus is on the dialog itself (F-237).
  await expect(shown).toBeFocused();
  for (const text of has) await expect(shown).toContainText(text);
  await page.keyboard.press("Escape");
  await expect(shown).toHaveCount(0);
  await expect(focused).toBeFocused();
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 50 });
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  });
  await page.goto("/e2e.html");
  await expect(explorer(page)).toBeVisible();
});

test("a11y_30_f1_explains_each_place_and_gives_the_focus_back", async ({
  page,
}) => {
  const mod = (await primary(page)) === "Meta" ? "Cmd" : "Ctrl";
  const said = await spoken(page);
  const check = async (
    focused: Locator,
    place: string,
    has: readonly (string | RegExp)[],
  ) => {
    await focused.focus();
    await helpOf(page, focused, place, has);
  };
  await check(
    page.getByRole("button", { name: "File", exact: true }),
    "Top bar",
    [
      `Save the project${mod === "Cmd" ? "Cmd+S" : "Ctrl+S"}`,
      "After you close this help, Shift+F1 lists all shortcuts here.",
    ],
  );
  await check(
    page.getByRole("button", { name: "Play", exact: true }),
    "Transport",
    [
      "Left and Right",
      "Go to a time…In the command palette",
      "Play fasterIn the command palette",
    ],
  );
  await check(
    region(page, "Project").getByRole("button", { name: "Show Readings" }),
    "Project",
    ["Show puts a file in the workspace"],
  );
  await check(tab(page, "Plot"), "Workspace", ["Previous or next tab"]);
  await check(explorer(page), "Chart explorer", [
    /^Help: Chart explorerIf the arrow keys do not move through the chart/,
    "Next at this levelArrowRight",
    "Where am IW",
  ]);
  await check(page.getByRole("button", { name: "Zoom in" }), "Plot", [
    "The buttons zoom in and out",
  ]);
  await check(
    page
      .getByRole("complementary", { name: "Inspector" })
      .getByRole("button", { name: "Audification calculator" }),
    "Function and speed-up",
    ["The audification calculator"],
  );
  await check(
    page.getByRole("separator", { name: "Resize Inspector" }),
    "Region edge",
    ["Collapse the regionEnter"],
  );
  await check(tab(page, "Announcements"), "Status", ["Diagnostics"]);
  await tab(page, "Streams").press("Enter");
  await check(page.getByRole("tabpanel", { name: "Streams" }), "Streams", [
    "Connect to a live stream…",
  ]);
  await tab(page, "Spec").press("Enter");
  await check(
    page.getByRole("textbox", { name: "Spec (JSON)" }),
    "Spec editor",
    [`Apply the spec`, "Leave the editor"],
  );
  // The screen reader reads the help; the announcer says nothing.
  expect(await said()).toEqual([]);
});

test("a11y_30_help_in_the_table_names_its_keys_and_leaves_the_cursor", async ({
  page,
}) => {
  await tab(page, "Table").press("Enter");
  const cell = page
    .locator('[role="row"][aria-rowindex="4"] [role="gridcell"]')
    .first();
  await cell.focus();
  const sets = async () =>
    (await (await host(page)).evaluate((mock) => mock.cursorSets())).length;
  await expect.poll(sets).toBe(1);
  const mod = (await primary(page)) === "Meta" ? "Cmd" : "Ctrl";
  await helpOf(page, cell, "Table", [
    "Move between cellsArrow keys",
    `First or last cell of the whole table${mod}+Home and ${mod}+End`,
    "Go to row…In the command palette",
  ]);
  expect(await sets()).toBe(1);
  await page.keyboard.press("F1");
  await expect(help(page, "Table")).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);
});

test("kb_09_help_opens_over_a_dialog_and_closes_alone", async ({ page }) => {
  await explorer(page).focus();
  await page.keyboard.press(`${await primary(page)}+O`);
  const dialog = page.getByRole("dialog", {
    name: "Open a project, data or chart file",
  });
  const field = dialog.getByRole("textbox", { name: "File" });
  await expect(field).toBeFocused();
  await page.keyboard.insertText("C:/data/te");
  await page.keyboard.press("F1");
  const shown = help(page, "Dialog");
  await expect(shown).toBeFocused();
  // Shift+F1 does nothing in a dialog, so it is not offered there.
  await expect(shown).not.toContainText("lists all shortcuts");
  // In the help itself F1 changes nothing, and never opens a second one.
  await page.keyboard.press("F1");
  await expect(help(page)).toHaveCount(1);
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(shown).toHaveCount(0);
  await expect(field).toBeFocused();
  await expect(field).toHaveValue("C:/data/te");
  await page.keyboard.type("mps");
  await expect(field).toHaveValue("C:/data/temps");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(explorer(page)).toBeFocused();
});

test("kb_09_help_over_the_palette_and_from_the_palette", async ({ page }) => {
  await tab(page, "Table").press("Enter");
  await tab(page, "Table").focus();
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  const input = page.getByRole("dialog").getByRole("searchbox");
  await expect(input).toBeFocused();
  await helpOf(page, input, "Command palette", ["Run the command"]);
  // Chosen in the palette, it explains the place the palette was opened from.
  await page.keyboard.insertText("help for the focused");
  await expect(page.getByRole("menuitem")).toHaveCount(1);
  await page.keyboard.press("Enter");
  await expect(help(page, "Workspace")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(help(page)).toHaveCount(0);
  await expect(tab(page, "Table")).toBeFocused();
});

test("kb_09_in_an_open_menu_or_list_f1_does_nothing", async ({ page }) => {
  const file = page.getByRole("button", { name: "File", exact: true });
  await file.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menuitem").first()).toBeFocused();
  await page.keyboard.press("F1");
  await expect(page.getByRole("menuitem").first()).toBeFocused();
  await expect(help(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(file).toBeFocused();
  await page.keyboard.press(`${await primary(page)}+E`);
  const format = page
    .getByRole("dialog", { name: "Export audio" })
    .getByRole("button", { name: /Format/ });
  await expect(format).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("option").first()).toBeFocused();
  await page.keyboard.press("F1");
  await expect(page.getByRole("option").first()).toBeFocused();
  await expect(help(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(format).toBeFocused();
  await helpOf(page, format, "Dialog", ["Close the dialog"]);
});

test("keyboard_13_help_shows_the_keys_as_they_are_bound_now", async ({
  page,
}) => {
  await expect(explorer(page)).toHaveAccessibleDescription(
    "Arrow keys move through the chart. Press F1 for help.",
  );
  await explorer(page).focus();
  await page.keyboard.press(`${await primary(page)}+Comma`);
  const preferences = page.getByRole("dialog", { name: "Preferences" });
  await preferences
    .getByRole("button", {
      name: "Change keys for Help for the focused element",
    })
    .press("Enter");
  const recorder = page.getByRole("dialog", { name: /^Change keys for/ });
  await expect(recorder.getByRole("textbox")).toBeFocused();
  // The recorder takes every key it is given, F1 too.
  await page.keyboard.press("F1");
  await expect(help(page)).toHaveCount(0);
  await expect(recorder).toContainText("F1");
  await page.keyboard.press("Control+Shift+F9");
  await expect(recorder).toContainText("Ctrl+Shift+F9 is free.");
  await recorder.getByRole("button", { name: "Save" }).press("Enter");
  await expect(recorder).toHaveCount(0);
  await expect
    .poll(async () =>
      Object.values(
        (await (await host(page)).evaluate((mock) => mock.settings())).keymap,
      ),
    )
    .toEqual(["Ctrl+Shift+F9"]);
  await expect(
    preferences.getByRole("button", {
      name: "Change keys for Help for the focused element",
    }),
  ).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(preferences).toHaveCount(0);
  await expect(explorer(page)).toHaveAccessibleDescription(
    "Arrow keys move through the chart. Press Ctrl+Shift+F9 for help.",
  );
  await tab(page, "Plot").focus();
  await page.keyboard.press("F1");
  await page.keyboard.press("Control+Shift+F9");
  await expect(help(page, "Workspace")).toBeVisible();
});

test("f_298_a_dialog_over_another_gives_the_focus_back_on_a_slow_machine", async ({
  page,
}) => {
  // A slow machine: while `slow`, no frame comes, and the timers of 400 ms and more that were
  // started before run out in between.
  await page.addInitScript(() => {
    const frame = window.requestAnimationFrame.bind(window);
    const later = window.setTimeout.bind(window);
    const forget = window.clearTimeout.bind(window);
    const frames: FrameRequestCallback[] = [];
    const timers = new Map<number, () => void>();
    let slow = false;
    Object.assign(window, {
      requestAnimationFrame: (run: FrameRequestCallback) =>
        slow ? frames.push(run) : frame(run),
      setTimeout: (run: () => void, ms?: number, ...args: unknown[]) => {
        const id = later(
          () => {
            if (timers.delete(id) || (ms ?? 0) < 400) run();
          },
          ms,
          ...args,
        );
        if ((ms ?? 0) >= 400) timers.set(id, run);
        return id;
      },
      clearTimeout: (id: number) => {
        timers.delete(id);
        forget(id);
      },
      __SLOW__: () => {
        slow = true;
      },
      __RUN_OUT__: () => {
        const due = [...timers.values()];
        timers.clear();
        for (const run of due) run();
        slow = false;
        for (const run of frames.splice(0)) frame(run);
      },
    });
  });
  await page.reload();
  // This focus comes from no key and no mouse, as one that a screen reader sets.
  await explorer(page).focus();
  await page.keyboard.press(`${await primary(page)}+Comma`);
  const change = page
    .getByRole("dialog", { name: "Preferences" })
    .getByRole("button", {
      name: "Change keys for Help for the focused element",
    });
  await change.press("Enter");
  const recorder = page.getByRole("dialog", { name: /^Change keys for/ });
  await expect(recorder.getByRole("textbox")).toBeFocused();
  const cancel = recorder.getByRole("button", { name: "Cancel" });
  await cancel.focus();
  const call = (name: string) =>
    page.evaluate((n) => {
      (Reflect.get(window, n) as () => void)();
    }, name);
  await call("__SLOW__");
  await page.keyboard.press("Enter");
  await expect(recorder).toHaveCount(0);
  await call("__RUN_OUT__");
  await expect(change).toBeFocused();
});
