// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The spec editor (B05-T03; keyboard-and-navigation §5.9, §5.10; A11Y-05, A11Y-29, FR-112).
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

/** A spec whose pitch names a field the data does not have (SNR-SPEC-070). */
const BROKEN = `{
  "specVersion": "0.4",
  "mode": "analysis",
  "tracks": [
    {
      "id": "temperature",
      "mark": "tone",
      "channels": {
        "pitch": {
          "field": "tempx"
        }
      }
    }
  ]
}`;

interface Mock {
  commands(): string[];
  specText(): string | null;
  settings(): { editor: { autoComplete: boolean } };
}

const host = (page: Page) =>
  page.evaluateHandle(() => Reflect.get(window, "__SONARITHM_MOCK__") as Mock);
const specText = async (page: Page) =>
  (await host(page)).evaluate((m) => m.specText());
const sent = async (page: Page, command: string) =>
  (await host(page)).evaluate(
    (m, wanted) => m.commands().filter((c) => c === wanted).length,
    command,
  );

const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const assertive = (page: Page) =>
  page.locator('[data-announcer] [aria-live="assertive"]');
const editor = (page: Page) =>
  page.getByRole("textbox", { name: "Spec (JSON)" });
const summary = (page: Page) => page.locator("#spec-summary");

/** The platform's Primary modifier as the app sees it (KB-07; WebKit reports a Mac). */
async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/** Opens the Spec tab from the workspace's tab list and waits for the editor to load. */
async function openSpecTab(page: Page) {
  await page.getByRole("tab", { name: "Plot" }).focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("tab", { name: "Spec" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(editor(page)).toBeVisible();
  // React Aria gives a tab panel with nothing tabbable a tabindex of 0 and drops it when a
  // mutation observer sees the editor; until then a Tab lands on the panel, which WebKit then
  // blurs (F-228). Wait for the panel to settle.
  await expect(
    page.getByRole("tabpanel", { name: "Spec" }),
  ).not.toHaveAttribute("tabindex");
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript((spec) => {
    Reflect.set(window, "__SONARITHM_MOCK_SPEC__", spec);
    // Browsers keep 250 entries unless told otherwise, and the development server sends
    // each module on its own, so the editor's would not be among them.
    performance.setResourceTimingBufferSize(5_000);
  }, BROKEN);
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
});

test("pb_07_codemirror_loads_only_when_the_spec_tab_opens", async ({
  page,
}) => {
  const loaded = () =>
    page.evaluate(() =>
      performance
        .getEntriesByType("resource")
        .some((entry) => entry.name.includes("@codemirror")),
    );
  expect(await loaded()).toBe(false);
  await openSpecTab(page);
  expect(await loaded()).toBe(true);
});

test("t_12_edit_the_spec_find_and_fix_a_diagnostic", async ({
  page,
  browserName,
}) => {
  const mod = await primary(page);
  await openSpecTab(page);
  // Tab from the tab list reaches the editor: one Tab stop, named, with its summary.
  await page.keyboard.press("Tab");
  await expect(editor(page)).toBeFocused();
  await expect(summary(page)).toHaveText("1 error, 0 warnings, 0 notes.");
  await expect(editor(page)).toHaveAccessibleDescription(
    "1 error, 0 warnings, 0 notes.",
  );
  // Typing and validating never spoke.
  await expect(polite(page)).toHaveText("");

  // F8 goes to the diagnostic and says it, with its place, code and message.
  await page.keyboard.press("F8");
  await expect(polite(page)).toHaveText(
    'Error, line 10, column 11. SNR-SPEC-070: The data has no field "tempx". Name a field of the data, or declare it in `data.fields`.',
  );
  // The mark is a solid underline, not colour alone (DL-X08).
  await expect(page.locator(".cm-lintRange-error")).toHaveCSS(
    "text-decoration-style",
    "solid",
  );

  // Fix it from the caret: replace the property with a field the data has.
  await page.keyboard.press("Shift+End");
  await page.keyboard.press("Backspace");
  await page.keyboard.type('"field": "temperature"');
  await expect(summary(page)).toHaveText("No problems.");

  // Primary+Enter applies the spec and says what the compile made.
  await page.keyboard.press(`${mod}+Enter`);
  await expect(polite(page)).toHaveText(
    "Spec applied. Compiled 1 track, 12.5 seconds.",
  );
  expect(await specText(page)).toContain('"field": "temperature"');
  await expect(editor(page)).toBeFocused();

  // Firefox skips only this scan: Playwright 1.65's Firefox crashes when axe runs after a
  // named lookup (F-226; remove with #487).
  if (browserName === "firefox") {
    test.info().annotations.push({
      type: "fixme",
      description:
        "axe scan skipped in Firefox: microsoft/playwright#43967 (Mozilla bug 2090055); remove with #487",
    });
  } else {
    expect(await seriousViolations(page)).toEqual([]);
  }
});

test("enter_on_a_diagnostic_goes_to_its_place_in_the_editor", async ({
  page,
}) => {
  await openSpecTab(page);
  await expect(summary(page)).toHaveText("1 error, 0 warnings, 0 notes.");
  await page.getByRole("tab", { name: "Announcements" }).focus();
  await page.keyboard.press("ArrowRight");
  const grid = page.getByRole("grid", { name: "Diagnostics" });
  await expect(grid).toBeVisible();
  const row = grid.getByRole("row");
  await expect(row).toHaveCount(1);
  await expect(row).toContainText("Error");
  await expect(row).toContainText("SNR-SPEC-070");
  await expect(row).toContainText("Line 10, column 11");
  await page.keyboard.press("Tab");
  await expect(row).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(editor(page)).toBeFocused();
  await expect(polite(page)).toHaveText(
    /^Error, line 10, column 11\. SNR-SPEC-070/,
  );
  // The caret is at the diagnostic: F8 from here wraps round to the same one.
  await page.keyboard.press("F8");
  await expect(polite(page)).toHaveText(/^Error, line 10, column 11\./);
});

test("undo_says_which_history_it_stepped", async ({ page }) => {
  const mod = await primary(page);
  await openSpecTab(page);
  await page.keyboard.press("Tab");
  await expect(editor(page)).toBeFocused();
  // Apply once, so the spec history has an edit.
  await page.keyboard.press(`${mod}+End`);
  await page.keyboard.type("\n");
  await page.keyboard.press(`${mod}+Enter`);
  await expect(polite(page)).toHaveText(
    /^Spec applied, not compiled: 1 error\./,
  );
  expect(await sent(page, "spec_set")).toBe(1);

  // Typing, then Primary+Z: the editor's own undo, said as a text edit.
  await page.keyboard.type(" ");
  await expect(summary(page)).toHaveText("Checking the spec.");
  // CodeMirror takes Primary from navigator.platform, the app from the user agent. On a real
  // Mac both say Cmd; Playwright's WebKit on Windows reports a Mac agent on a Win32 platform.
  const textMod = await page.evaluate(() =>
    navigator.platform.includes("Mac") ? "Meta" : "Control",
  );
  await page.keyboard.press(`${textMod}+z`);
  await expect(polite(page)).toHaveText("Undid a text edit.");
  expect(await sent(page, "history_undo")).toBe(0);

  // No typing left to undo: Primary+Z (the app's) steps the spec history, and says so.
  await page.keyboard.press(`${mod}+z`);
  await expect(polite(page)).toHaveText("Undid spec change: Set spec");
  expect(await sent(page, "history_undo")).toBe(1);

  // Outside the editor, Redo is the spec history's.
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press(mod === "Meta" ? "Meta+Shift+z" : "Control+y");
  await expect(polite(page)).toHaveText("Redid spec change: Set spec");
  expect(await sent(page, "history_redo")).toBe(1);
});

test("a_change_outside_the_editor_shows_in_it_and_keeps_unapplied_edits", async ({
  page,
}) => {
  const mod = await primary(page);
  await openSpecTab(page);
  await page.keyboard.press("Tab");
  await page.keyboard.press(`${mod}+End`);
  await page.keyboard.type("\n");
  await page.keyboard.press(`${mod}+Enter`);
  await expect(polite(page)).toHaveText(/^Spec applied/);
  const applied = await specText(page);

  // With nothing unapplied, an undo made outside the editor shows in it at once.
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press(`${mod}+z`);
  await expect(polite(page)).toHaveText("Undid spec change: Set spec");
  expect(await specText(page)).toBe(BROKEN);
  await expect(editor(page)).toHaveText(/tempx/);
  expect((await editor(page).textContent())?.length).toBeLessThan(
    applied?.length ?? 0,
  );

  // With unapplied edits, they are kept and the editor says the spec changed.
  await page.keyboard.press("Tab");
  await page.keyboard.press(`${mod}+End`);
  await page.keyboard.type(" ");
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press(mod === "Meta" ? "Meta+Shift+z" : "Control+y");
  // In the Spec tab; the announcement history logs it too since #502.
  await expect(
    page
      .getByRole("tabpanel", { name: "Spec" })
      .getByText(
        "The spec changed outside the editor. Your unapplied edits are kept.",
      ),
  ).toBeVisible();
  const edited = await editor(page).textContent();
  const load = page.getByRole("button", { name: "Load the current spec" });
  await load.focus();
  await page.keyboard.press("Enter");
  await expect(load).toBeHidden();
  expect(await editor(page).textContent()).toBe(
    (await specText(page))?.replaceAll("\n", ""),
  );
  // The button is gone, so the focus moves to the editor rather than the page, and the
  // load is one edit there: Undo brings the unapplied edits back (#505 review).
  await expect(editor(page)).toBeFocused();
  // Said last; what was said just before may still be in the same announcement (F-233).
  await expect(polite(page)).toHaveText(
    /Loaded the current spec\. Undo in the editor brings your edits back\.$/,
  );
  await page.keyboard.press(`${await textPrimary(page)}+z`);
  await expect(editor(page)).toHaveText(edited ?? "");
});

test("typing_while_apply_compiles_keeps_the_typing_and_checks_it", async ({
  page,
}) => {
  const mod = await primary(page);
  await openSpecTab(page);
  await page.keyboard.press("Tab");
  await expect(editor(page)).toBeFocused();
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_MS__", 1500);
  });
  await page.keyboard.press(`${mod}+End`);
  await page.keyboard.type("\n");
  await page.keyboard.press(`${mod}+Enter`);
  // The spec is set; the compile is still running. Text typed now is a new edit.
  await expect.poll(() => sent(page, "spec_set")).toBe(1);
  await page.keyboard.type("x");
  await expect(polite(page)).toHaveText(
    /^Spec applied, not compiled: 1 error\./,
  );
  // The check that counts is of the text in the editor (a syntax error now), not of the
  // applied spec the compile reported.
  await expect(summary(page)).toHaveText("1 error, 0 warnings, 0 notes.");
  await page.keyboard.press("F8");
  await expect(polite(page)).toHaveText(/SNR-SPEC-001/);
  // The typing survived the reset of the text history: one text undo, then the spec's.
  const textMod = await textPrimary(page);
  await page.keyboard.press(`${textMod}+z`);
  await expect(polite(page)).toHaveText("Undid a text edit.");
  await page.keyboard.press(`${mod}+z`);
  await expect(polite(page)).toHaveText("Undid spec change: Set spec");
});

test("b05_t03_typing_before_apply_is_answered_is_not_an_outside_change", async ({
  page,
}) => {
  const mod = await primary(page);
  await openSpecTab(page);
  await page.keyboard.press("Tab");
  await expect(editor(page)).toBeFocused();
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_SPEC_SET_MS__", 1000);
  });
  await page.keyboard.press(`${mod}+End`);
  await page.keyboard.type("\n");
  await page.keyboard.press(`${mod}+Enter`);
  // The app core has not answered yet, so this is typed on top of the text being applied.
  await expect.poll(() => sent(page, "spec_set")).toBe(1);
  await page.keyboard.type("zz");
  await expect(polite(page)).toHaveText(/^Spec applied/);
  const notice = page.getByRole("button", { name: "Load the current spec" });
  await expect(notice).toHaveCount(0);
  await expect(editor(page)).toHaveText(/zz/);
  await expect(page.getByText(/changed outside the editor/)).toHaveCount(0);

  // The applied text is the base now: a change made elsewhere does count, and is said.
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press(`${mod}+z`);
  await expect(notice).toBeVisible();
  await expect(editor(page)).toHaveText(/zz/);
});

test("a_check_that_fails_says_so_and_the_next_change_checks_again", async ({
  page,
}) => {
  await openSpecTab(page);
  await page.keyboard.press("Tab");
  await expect(summary(page)).toHaveText("1 error, 0 warnings, 0 notes.");
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_VALIDATE_FAILURES__", 1);
  });
  await page.keyboard.press(`${await textPrimary(page)}+End`);
  await page.keyboard.type(" ");
  await expect(summary(page)).toHaveText(
    "Could not check the spec. It is checked again at your next change.",
  );
  // The Diagnostics tab says the same, not "Checking" (#505 re-review).
  await page.getByRole("tab", { name: "Diagnostics" }).focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("grid", { name: "Diagnostics" }).getByRole("row"),
  ).toHaveText([
    "Could not check the spec. It is checked again at your next change.",
  ]);
  await editor(page).focus();
  await page.keyboard.press(`${await textPrimary(page)}+End`);
  await page.keyboard.type(" ");
  await expect(summary(page)).toHaveText("1 error, 0 warnings, 0 notes.");
});

test("apply_with_no_change_adds_no_history_entry", async ({ page }) => {
  const mod = await primary(page);
  await openSpecTab(page);
  await page.keyboard.press("Tab");
  await page.keyboard.press(`${mod}+Enter`);
  await expect(polite(page)).toHaveText(/^Spec applied/);
  expect(await sent(page, "spec_set")).toBe(1);
  // The spec was already this text: there is nothing to undo.
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press(`${mod}+z`);
  await expect(polite(page)).toHaveText("Nothing to undo.");
});

test("b05_t03_preferences_turn_on_completion_while_typing_by_keyboard", async ({
  page,
}) => {
  const mod = await primary(page);
  await page.keyboard.press(`${mod}+Comma`);
  const dialog = page.getByRole("dialog", { name: "Preferences" });
  const toggle = dialog.getByRole("switch", {
    name: "Show completions while typing",
  });
  await expect(toggle).not.toBeChecked();
  await expect(toggle).toHaveAccessibleDescription(
    /completions open only when you ask/,
  );
  await toggle.focus();
  await page.keyboard.press("Space");
  await expect(toggle).toBeChecked();
  await expect
    .poll(async () =>
      (await host(page)).evaluate((m) => m.settings().editor.autoComplete),
    )
    .toBe(true);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();

  // Now typing a key opens the list on its own.
  await openSpecTab(page);
  await page.keyboard.press("Tab");
  await page.keyboard.press(`${mod}+Home`);
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await page.keyboard.type('"na');
  // The typed text is in the editor before the list is looked for: on a slow Firefox
  // runner the check once came before the keys had landed (#528).
  await expect(editor(page)).toContainText('"na');
  await expect(page.getByRole("listbox")).toBeVisible();
});

test("completion_opens_on_request_and_tab_leaves_the_editor", async ({
  page,
}) => {
  const mod = await primary(page);
  await openSpecTab(page);
  await page.keyboard.press("Tab");
  await expect(editor(page)).toBeFocused();
  // Into the top-level object, after its brace: typing alone opens no list.
  await page.keyboard.press(`${mod}+Home`);
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await page.keyboard.type('"na');
  // As above: the text first, then the request (#528).
  await expect(editor(page)).toContainText('"na');
  await expect(page.getByRole("listbox")).toHaveCount(0);
  const list = page.getByRole("listbox");
  // Primary+I again if the first press came before the editor was ready for it; a second
  // press while the list is open changes nothing.
  await expect(async () => {
    if ((await list.count()) === 0) await page.keyboard.press(`${mod}+i`);
    await expect(list).toBeVisible({ timeout: 1000 });
  }).toPass({ timeout: 10_000 });
  const option = list.getByRole("option", { name: /"name"/ });
  await expect(option).toHaveAttribute("aria-selected", "true");
  // CodeMirror ignores Enter for 75 ms after the list opens (its interactionDelay), so a
  // key pressed while typing fast is not taken as a choice.
  await page.waitForTimeout(150);
  await page.keyboard.press("Enter");
  await expect(editor(page)).toContainText('"name": ');
  await expect(list).toHaveCount(0);
  // Tab is not indentation: it leaves the editor (keyboard §5.9).
  await page.keyboard.press("Tab");
  await expect(editor(page)).not.toBeFocused();
});

/** CodeMirror's Primary key: from `navigator.platform` (see `undo_says_which_history…`). */
async function textPrimary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.platform.includes("Mac"));
  return mac ? "Meta" : "Control";
}

test("unapplied_edits_and_their_undo_survive_a_tab_switch", async ({
  page,
}) => {
  await openSpecTab(page);
  await page.keyboard.press("Tab");
  await expect(editor(page)).toBeFocused();
  await page.keyboard.press(`${await textPrimary(page)}+End`);
  await page.keyboard.type(" ");
  await expect(summary(page)).toHaveText("Checking the spec.");
  // To the Table tab and back.
  const spec = page.getByRole("tab", { name: "Spec" });
  await spec.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(page.getByRole("tab", { name: "Table" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  // The hidden panel cannot be reached or read.
  await expect(editor(page)).toBeHidden();
  await page.keyboard.press("ArrowRight");
  await expect(editor(page)).toBeVisible();
  await expect(editor(page)).toHaveText(/\} $/);
  // Its text undo history is still there.
  await editor(page).focus();
  await page.keyboard.press(`${await textPrimary(page)}+z`);
  await expect(polite(page)).toHaveText("Undid a text edit.");
  await expect(editor(page)).not.toHaveText(/\} $/);
});

test("the_diagnostics_tab_lists_only_the_text_in_the_editor", async ({
  page,
}) => {
  await openSpecTab(page);
  await expect(summary(page)).toHaveText("1 error, 0 warnings, 0 notes.");
  const diagnostics = page.getByRole("tab", { name: "Diagnostics" });
  await diagnostics.focus();
  await page.keyboard.press("Enter");
  const grid = page.getByRole("grid", { name: "Diagnostics" });
  await expect(grid.getByRole("row")).toHaveCount(1);
  // Clearing the editor clears the list; nothing old is left to jump to.
  await page.keyboard.press("F6");
  await editor(page).focus();
  await page.keyboard.press(`${await textPrimary(page)}+a`);
  await page.keyboard.press("Delete");
  await expect(summary(page)).toHaveText("No problems.");
  // React Aria's grid list shows its empty state in a row of its own.
  await expect(grid.getByRole("row")).toHaveText(["No diagnostics."]);
});

test("a_part_that_fails_to_load_says_so_in_its_tab", async ({ page }) => {
  await page.route("**/src/spec/SpecEditor.tsx*", (route) => route.abort());
  await page.getByRole("tab", { name: "Plot" }).focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect(
    page.getByRole("tabpanel", { name: "Spec" }).getByRole("alert"),
  ).toHaveText(
    /^Spec \(JSON\) could not load: .+ Close SONARITHM and start it again to retry\.$/,
  );
  // The rest of the app still works.
  await expect(page.getByRole("tab", { name: "Table" })).toBeVisible();
  // A command that needs the editor says it is not there, rather than waiting for it.
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await page.keyboard.type("Edit the spec");
  await page.keyboard.press("Enter");
  await expect(assertive(page)).toHaveText(
    "The spec editor is not available: it could not load. Close SONARITHM and start it again to retry.",
  );
});

/** Where the tabs, the heading's region and the editor are, and what has scrolled. */
const layout = (page: Page) =>
  page.evaluate(() => {
    const main = document.querySelector("main");
    const tab = main?.querySelector('[role="tab"]')?.getBoundingClientRect();
    const box = main?.getBoundingClientRect();
    const scroller = main?.querySelector(".cm-scroller");
    return {
      workspaceScrolls:
        main === null ||
        main.scrollWidth > main.clientWidth ||
        main.scrollHeight > main.clientHeight ||
        main.scrollLeft !== 0 ||
        main.scrollTop !== 0,
      tabInView:
        tab !== undefined &&
        box !== undefined &&
        tab.left >= box.left &&
        tab.top >= box.top,
      editorScrolledRight: (scroller?.scrollLeft ?? 0) > 0,
      editorScrolledDown: (scroller?.scrollTop ?? 0) > 0,
    };
  });

for (const size of [
  { width: 1457, height: 860 },
  { width: 1100, height: 800 },
  { width: 800, height: 700 },
]) {
  test(`b05_t03_a_long_spec_scrolls_only_the_editor_at_${String(size.width)}_px`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await openSpecTab(page);
    await editor(page).focus();
    // One long line, as minified JSON is; the caret ends at its end.
    await page.keyboard.insertText(`{"title": "${"rainfall ".repeat(80)}"}`);
    await expect
      .poll(() => layout(page))
      .toEqual({
        workspaceScrolls: false,
        tabInView: true,
        editorScrolledRight: true,
        editorScrolledDown: false,
      });
    // Then more lines than fit.
    await page.keyboard.insertText("\n".repeat(120));
    await expect
      .poll(() => layout(page))
      .toEqual({
        workspaceScrolls: false,
        tabInView: true,
        editorScrolledRight: false,
        editorScrolledDown: true,
      });
  });
}
