// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The project UI by keyboard alone (B05-T09).
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { expectNoSeriousViolations } from "./axe.ts";
import { startOutsideRegions } from "./keyboard.ts";

const fileButton = (page: Page) =>
  page.getByRole("button", { name: "File", exact: true });

const menu = (page: Page) => page.getByRole("menu", { name: "File" });

async function start(page: Page): Promise<void> {
  await page.goto("/e2e.html");
  await expect(
    page
      .getByRole("tabpanel", { name: "Plot" })
      .locator('[data-state="ready"]', { hasText: "No dataset is open." }),
  ).toBeVisible();
}

test.beforeEach(async ({ page }) => {
  await start(page);
});

test("b05_t09_the_file_menu_runs_a_command_and_gets_the_focus_back", async ({
  page,
  browserName,
}) => {
  await fileButton(page).focus();
  await page.keyboard.press("Enter");
  await expect(menu(page)).toBeVisible();
  const open = menu(page).getByRole("menuitem", {
    name: "Open a project, data or chart file…",
  });
  // New is first; Open is next.
  await expect(
    menu(page).getByRole("menuitem", { name: "New project" }),
  ).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(open).toBeFocused();
  // The current key is the item's description, not part of its name.
  await expect(open).toHaveAccessibleDescription(/^(Ctrl\+O|⌘O|Cmd\+O)$/);
  await expectNoSeriousViolations(page, browserName);

  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", {
    name: "Open a project, data or chart file",
  });
  await expect(menu(page)).toHaveCount(0);
  // The dialog keeps the focus: the closing menu does not take it back.
  await expect(dialog.getByRole("textbox", { name: "File" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(fileButton(page)).toBeFocused();
});

test("b05_t09_escape_closes_the_file_menu_and_returns_to_its_button", async ({
  page,
}) => {
  await fileButton(page).focus();
  await page.keyboard.press("ArrowDown");
  await expect(menu(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(menu(page)).toHaveCount(0);
  await expect(fileButton(page)).toBeFocused();
});

test("b05_t09_f6_still_lands_on_play_once_there_is_a_score", async ({
  page,
}) => {
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        loadScore(durationS: number): void;
      }
    ).loadScore(4);
  });
  const play = page
    .getByRole("toolbar", { name: "Transport" })
    .getByRole("button", { name: "Play" });
  await expect(play).toBeEnabled();
  await startOutsideRegions(page);
  await page.keyboard.press("F6");
  await expect(play).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(fileButton(page)).toBeFocused();
});

interface Mock {
  commands(): string[];
  closing(): string[];
  requestClose(): void;
  drop(paths: string[]): void;
  specText(): string | null;
}

/** Calls the mock host's `name` in the page. */
const mock = <K extends keyof Mock>(
  page: Page,
  name: K,
  ...args: Parameters<Mock[K]>
) =>
  page.evaluate(
    ([key, rest]) => {
      const host = Reflect.get(window, "__SONARITHM_MOCK__") as Record<
        string,
        (...values: unknown[]) => unknown
      >;
      return host[key]?.(...rest);
    },
    [name, args] as const,
  ) as Promise<ReturnType<Mock[K]>>;

/** The commands that write, replace or delete, in the order the UI sent them. */
const acts = async (page: Page) =>
  (await mock(page, "commands")).filter((command) =>
    /^project_(new|open|open_recent|save|save_as|data_choice|recover|discard_recovery)$/.test(
      command,
    ),
  );

/** Every text the live regions show from now on, in order. */
async function listen(page: Page): Promise<() => Promise<string[]>> {
  await page.evaluate(() => {
    const said: string[] = [];
    Reflect.set(window, "__said", said);
    for (const region of document.querySelectorAll(
      "[data-announcer] [aria-live]",
    )) {
      new MutationObserver(() => {
        const text = region.textContent;
        if (text !== "") said.push(text);
      }).observe(region, {
        childList: true,
        characterData: true,
        subtree: true,
      });
    }
  });
  return () =>
    page.evaluate(() => [...(Reflect.get(window, "__said") as string[])]);
}

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

const press = async (page: Page, key: string) => {
  await page.keyboard.press(`${await primary(page)}+${key}`);
};

const region = (page: Page) =>
  page.getByRole("navigation", { name: "Project" });
const name = (page: Page, text: string) =>
  region(page).getByRole("heading", { level: 3, name: text, exact: true });

/** Opens `path` with "Open…", typed. */
async function openFile(page: Page, path: string): Promise<void> {
  await press(page, "O");
  const field = page
    .getByRole("dialog", { name: "Open a project, data or chart file" })
    .getByRole("textbox", { name: "File" });
  await expect(field).toBeFocused();
  await page.keyboard.type(path);
  await page.keyboard.press("Enter");
}

/** Sets a spec that nothing has saved, through the Spec tab. */
async function makeWork(page: Page): Promise<void> {
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press("Enter");
  const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
  await editor.focus();
  await page.keyboard.insertText('{"specVersion":"0.4","tracks":[]}');
  await press(page, "Enter");
  await expect(region(page)).toContainText("Unsaved changes");
  // Said before the test starts to listen.
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toContainText("Spec applied.");
}

/** Runs a palette command by its name. */
async function run(page: Page, command: string): Promise<void> {
  await press(page, "Shift+P");
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(command);
  await page.keyboard.press("Enter");
}

const question = (page: Page, title: string | RegExp) =>
  page.getByRole("alertdialog", { name: title });

test("b05_t09_a_project_opens_by_path_and_is_named_everywhere", async ({
  page,
}) => {
  await expect(page).toHaveTitle("Untitled project - SONARITHM");
  const said = await listen(page);
  await openFile(page, "C:/Users/someone/work/Rainfall.sonarithm");
  await expect(name(page, "Rainfall")).toBeVisible();
  await expect(region(page)).toContainText("Saved");
  await expect(page).toHaveTitle("Rainfall - SONARITHM");
  await expect.poll(said).toEqual(["Rainfall opened."]);
  // Its spec is compiled, so it can be played, and its data is in the workspace.
  await expect.poll(() => mock(page, "commands")).toContain("compile");
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("textbox", { name: "Spec (JSON)" }),
  ).toContainText("temperature");
  // The next change shows in words, in both places.
  await page.getByRole("textbox", { name: "Spec (JSON)" }).focus();
  // A space before the JSON: a change that is still valid.
  await page.keyboard.type(" ");
  await press(page, "Enter");
  await expect(region(page)).toContainText("Unsaved changes");
  await expect(page).toHaveTitle("Rainfall, unsaved changes - SONARITHM");
  await expect(page.locator("body")).not.toContainText("someone");
});

test("b05_t09_cancel_keeps_the_open_dialog_and_changes_nothing", async ({
  page,
  browserName,
}) => {
  await makeWork(page);
  const before = await mock(page, "specText");
  const said = await listen(page);
  await openFile(page, "C:/work/Rainfall.sonarithm");
  const ask = question(page, "Save the changes to Untitled project?");
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await expectNoSeriousViolations(page, browserName);
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);
  // Back in the dialog, with the path still there.
  await expect(
    page
      .getByRole("dialog", { name: "Open a project, data or chart file" })
      .getByRole("textbox", { name: "File" }),
  ).toHaveValue("C:/work/Rainfall.sonarithm");
  await page.keyboard.press("Escape");
  expect(await acts(page)).toEqual([]);
  expect(await mock(page, "specText")).toBe(before);
  expect(await said()).toEqual([]);
  await expect(name(page, "Untitled project")).toBeVisible();
});

test("b05_t09_new_offers_to_save_and_a_cancelled_save_as_keeps_the_project", async ({
  page,
  browserName,
}) => {
  await makeWork(page);
  await press(page, "N");
  const ask = question(page, "Save the changes to Untitled project?");
  await expect(ask).toBeVisible();
  await ask.getByRole("button", { name: "Save", exact: true }).focus();
  await page.keyboard.press("Enter");
  const saveAs = page.getByRole("dialog", { name: "Save the project as" });
  await expect(saveAs).toBeVisible();
  await expectNoSeriousViolations(page, browserName);
  await page.keyboard.press("Escape");
  await expect(saveAs).toHaveCount(0);
  expect(await acts(page)).toEqual([]);
  await expect(region(page)).toContainText("Unsaved changes");
  // Saved this time, then the new project, whose editor is empty.
  await press(page, "N");
  await ask.getByRole("button", { name: "Save", exact: true }).focus();
  await page.keyboard.press("Enter");
  await saveAs.getByRole("textbox", { name: "File" }).focus();
  await page.keyboard.type("C:/work/first");
  const said = await listen(page);
  await page.keyboard.press("Enter");
  await expect(name(page, "Untitled project")).toBeVisible();
  // Both are heard, however close together they come.
  await expect
    .poll(async () => (await said()).join(" "))
    .toBe("first.sonarithm saved. New project");
  expect(await acts(page)).toEqual(["project_save_as", "project_new"]);
  await expect(
    page.getByRole("textbox", { name: "Spec (JSON)" }),
  ).not.toContainText("specVersion");
});

test("b05_t09_save_as_says_what_each_choice_means_and_never_replaces_unasked", async ({
  page,
  browserName,
}) => {
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_EXISTING__", ["taken.sonarithm"]);
  });
  await openFile(page, "C:/data/temps.csv");
  await expect(region(page)).toContainText("No changes yet");
  await makeWork(page);
  await press(page, "S");
  const saveAs = page.getByRole("dialog", { name: "Save the project as" });
  const include = saveAs.getByRole("radio", { name: "Include the data" });
  await expect(include).toBeChecked();
  await expect(include).toHaveAccessibleDescription(/Anyone you give the file/);
  await include.focus();
  await page.keyboard.press("ArrowDown");
  const link = saveAs.getByRole("radio", { name: "Link to the data files" });
  await expect(link).toBeChecked();
  await expect(link).toHaveAccessibleDescription(/stay where they are/);
  await expectNoSeriousViolations(page, browserName);
  await saveAs.getByRole("textbox", { name: "File" }).focus();
  await page.keyboard.type("C:/work/taken");
  await page.keyboard.press("Enter");
  const replace = question(page, "taken.sonarithm already exists. Replace it?");
  await expect(replace.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(replace).toHaveCount(0);
  await expect(saveAs).toBeVisible();
  await expect(region(page)).toContainText("Unsaved changes");
  const field = saveAs.getByRole("textbox", { name: "File" });
  await field.fill("C:/work/free");
  const said = await listen(page);
  await field.press("Enter");
  await expect(saveAs).toHaveCount(0);
  await expect(name(page, "free")).toBeVisible();
  await expect.poll(said).toEqual(["free.sonarithm saved."]);
  // Ctrl+S now saves to that file, with the choice kept and nothing asked.
  await page.getByRole("tab", { name: "Plot" }).focus();
  await press(page, "S");
  await expect.poll(() => acts(page)).toContain("project_save");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("b05_t09_save_asks_once_before_data_goes_into_a_project_without_any", async ({
  page,
  browserName,
}) => {
  await makeWork(page);
  await press(page, "S");
  const saveAs = page.getByRole("dialog", { name: "Save the project as" });
  // Without data there is nothing to choose.
  await expect(saveAs.getByRole("radio")).toHaveCount(0);
  await saveAs.getByRole("textbox", { name: "File" }).fill("C:/work/empty");
  await page.keyboard.press("Enter");
  await expect(name(page, "empty")).toBeVisible();
  await openFile(page, "C:/data/private.csv");
  await expect(region(page)).toContainText("Unsaved changes");
  await press(page, "S");
  const ask = page.getByRole("dialog", {
    name: "Include the new data in empty.sonarithm?",
  });
  await expect(ask).toBeVisible();
  await expectNoSeriousViolations(page, browserName);
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);
  expect(await acts(page)).toEqual(["project_save_as"]);
  await expect(region(page)).toContainText("Unsaved changes");
  await press(page, "S");
  await ask.getByRole("radio", { name: "Include the data" }).focus();
  await page.keyboard.press("ArrowDown");
  await ask.getByRole("button", { name: "Save", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(region(page)).toContainText("Saved");
  await press(page, "S");
  await expect
    .poll(() => acts(page))
    .toEqual([
      "project_save_as",
      "project_data_choice",
      "project_save",
      "project_save",
    ]);
});

test("b05_t09_closing_the_window_asks_and_only_an_answer_closes_it", async ({
  page,
}) => {
  await makeWork(page);
  await mock(page, "requestClose");
  const ask = question(page, "Save the changes to Untitled project?");
  await expect(ask).toBeVisible();
  // The host hears at once that the page is alive, and waits for the user.
  expect(await mock(page, "closing")).toEqual(["asking"]);
  const said = await listen(page);
  await mock(page, "requestClose");
  await expect
    .poll(said)
    .toEqual(["The window stays open until you answer this dialog."]);
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);
  expect(await mock(page, "closing")).toEqual(["asking", "asking"]);
  await mock(page, "requestClose");
  await ask.getByRole("button", { name: "Don't save" }).focus();
  await page.keyboard.press("Enter");
  await expect
    .poll(() => mock(page, "closing"))
    .toEqual(["asking", "asking", "asking", "close"]);
  expect(await acts(page)).toEqual([]);
});

test("b05_t09_a_data_file_only_opened_closes_without_a_question", async ({
  page,
}) => {
  await openFile(page, "C:/data/temps.csv");
  await expect.poll(() => mock(page, "commands")).toContain("dataset_open");
  await mock(page, "requestClose");
  await expect.poll(() => mock(page, "closing")).toEqual(["asking", "close"]);
});

test("b05_t09_edits_not_applied_in_the_spec_tab_are_asked_about", async ({
  page,
}) => {
  await openFile(page, "C:/work/Rainfall.sonarithm");
  await expect(name(page, "Rainfall")).toBeVisible();
  await page.getByRole("tab", { name: "Spec" }).focus();
  await page.keyboard.press("Enter");
  const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
  await expect(editor).toContainText("temperature");
  await editor.focus();
  await page.keyboard.type("zz");
  await press(page, "N");
  const ask = question(page, "Discard the edits in the Spec tab?");
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(editor).toContainText("zz");
  await press(page, "N");
  await ask.getByRole("button", { name: "Discard" }).focus();
  await page.keyboard.press("Enter");
  await expect(name(page, "Untitled project")).toBeVisible();
  await expect(editor).not.toContainText("zz");
  // The old project's text is not one Undo away in the new one.
  await editor.focus();
  await press(page, "Z");
  await expect(editor).not.toContainText("temperature");
});

test("b05_t09_a_dropped_project_opens_and_one_that_cannot_leaves_the_session", async ({
  page,
}) => {
  const said = await listen(page);
  await mock(page, "drop", ["C:/Users/someone/missing.sonarithm"]);
  await expect
    .poll(said)
    .toEqual([
      "`missing.sonarithm` cannot be opened: it does not exist or cannot be read.",
    ]);
  await expect(name(page, "Untitled project")).toBeVisible();
  await mock(page, "drop", ["C:/Users/someone/Rainfall.sonarithm"]);
  await expect(name(page, "Rainfall")).toBeVisible();
  // In the dialog the failure is an alert there, and is not said twice.
  await openFile(page, "C:/work/missing.sonarithm");
  await expect(page.getByRole("dialog").getByRole("alert")).toHaveText(
    "`missing.sonarithm` cannot be opened: it does not exist or cannot be read.",
  );
  expect((await said()).length).toBe(2);
});

test("b05_t09_recent_projects_open_from_the_menu_and_the_palette", async ({
  page,
  browserName,
}) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_RECENT__", [
      "a.sonarithm",
      "b.sonarithm",
      "a.sonarithm",
    ]);
  });
  await start(page);
  await fileButton(page).focus();
  await page.keyboard.press("Enter");
  const recent = menu(page).getByRole("menuitem", { name: "Open recent" });
  await recent.focus();
  await page.keyboard.press("ArrowRight");
  await expect(
    page.getByRole("menuitem", { name: "a.sonarithm, 1 of 2" }),
  ).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(name(page, "b")).toBeVisible();
  await run(page, "Open a recent project");
  const pick = page.getByRole("dialog", { name: "Open a recent project" });
  await expect(pick).toBeVisible();
  await expectNoSeriousViolations(page, browserName);
  const rows = pick.getByRole("row");
  await expect(rows.first()).toContainText("b.sonarithm");
  await rows.first().focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(name(page, "a")).toBeVisible();
  await expect(pick).toHaveCount(0);
});

const CRASHED = [
  { id: 4, modifiedS: 1_790_000_000 },
  { id: 2, modifiedS: 1_789_000_000 },
];

test("b05_t09_recovered_work_is_offered_once_without_taking_the_focus", async ({
  page,
  browserName,
}) => {
  await page.addInitScript(
    (offers) => {
      Reflect.set(window, "__SONARITHM_MOCK_RECOVERY__", offers);
      // The app core may answer after a closing dialog has given the focus back.
      Reflect.set(window, "__SONARITHM_MOCK_RECOVERY_DELAY__", 600);
    },
    CRASHED.slice(0, 1),
  );
  await start(page);
  const said = await listen(page);
  // The region has no control yet, so the focus starts on it, and stays there: the offer's
  // buttons do not take it.
  const first = region(page);
  await expect(first).toBeFocused();
  const work = region(page).getByRole("region", { name: "Recovered work" });
  await expect(work).toBeVisible();
  await expect
    .poll(said)
    .toEqual([
      "SONARITHM did not close properly last time. The Project region offers the work it had not saved.",
    ]);
  await expect(first).toBeFocused();
  await expectNoSeriousViolations(page, browserName);
  await work.getByRole("button", { name: /^Recover the work from / }).focus();
  await page.keyboard.press("Enter");
  await expect(work).toHaveCount(0);
  await expect(region(page)).toContainText("Unsaved changes");
  await expect
    .poll(async () => (await said()).at(-1))
    .toBe("The work is recovered. Save it to keep it.");
  // The button has gone, so the focus is on the project's name, not on the page.
  await expect(name(page, "Untitled project")).toBeFocused();
  expect((await said()).length).toBe(2);
});

test("b05_t09_discarding_recovered_work_asks_first", async ({
  page,
  browserName,
}) => {
  await page.addInitScript((offers) => {
    Reflect.set(window, "__SONARITHM_MOCK_RECOVERY__", offers);
    // The app core may answer after a closing dialog has given the focus back.
    Reflect.set(window, "__SONARITHM_MOCK_RECOVERY_DELAY__", 600);
  }, CRASHED);
  await start(page);
  const work = region(page).getByRole("region", { name: "Recovered work" });
  await expect(work.getByRole("button", { name: /^Recover/ })).toHaveCount(2);
  const discard = work.getByRole("button", {
    name: "Discard all recovered work…",
  });
  await discard.focus();
  await page.keyboard.press("Enter");
  const ask = question(page, "Discard the recovered work?");
  await expect(ask).toContainText("The work of 2 sessions is deleted");
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await expectNoSeriousViolations(page, browserName);
  await page.keyboard.press("Enter");
  await expect(ask).toHaveCount(0);
  await expect(discard).toBeFocused();
  expect(await acts(page)).toEqual([]);
  await page.keyboard.press("Enter");
  await ask.getByRole("button", { name: "Discard", exact: true }).focus();
  const said = await listen(page);
  await page.keyboard.press("Enter");
  await expect(work).toHaveCount(0);
  await expect.poll(said).toContain("The recovered work is deleted.");
  await expect(name(page, "Untitled project")).toBeFocused();
});

test("b05_t09_the_discard_question_stays_open_when_the_window_gets_narrow", async ({
  page,
}) => {
  await page.addInitScript((offers) => {
    Reflect.set(window, "__SONARITHM_MOCK_RECOVERY__", offers);
  }, CRASHED);
  await page.setViewportSize({ width: 1457, height: 860 });
  await start(page);
  await region(page)
    .getByRole("button", { name: "Discard all recovered work…" })
    .press("Enter");
  const ask = question(page, "Discard the recovered work?");
  const cancel = ask.getByRole("button", { name: "Cancel" });
  await expect(cancel).toBeFocused();
  // The Project region folds away, then shows one region at a time; the question stays.
  for (const width of [1100, 800]) {
    await page.setViewportSize({ width, height: 700 });
    await expect(
      page.locator(`[data-layout="${width === 800 ? "narrow" : "medium"}"]`),
    ).toBeAttached();
    await expect(cancel).toBeFocused();
  }
  await page.keyboard.press("Enter");
  await expect(ask).toHaveCount(0);
  expect(await acts(page)).toEqual([]);
  // The button that asked is not shown, so the focus goes to the workspace, not the page.
  await expect(page.getByRole("main")).toBeFocused();
});

test("b05_t09_changed_linked_data_is_checked_then_relinked", async ({
  page,
  browserName,
}) => {
  const said = await listen(page);
  await openFile(page, "C:/work/unavailable.sonarithm");
  await expect
    .poll(said)
    .toEqual(["unavailable opened. One linked data file is unavailable."]);
  const relink = region(page).getByRole("button", {
    name: "Check and relink this file",
  });
  await expect(relink).toHaveAccessibleDescription("sensor.csv");
  // The app core marks the name with backticks; the note shows it plainly.
  await expect(region(page)).toContainText(
    "The linked data sensor.csv has changed since the project was saved",
  );
  await expectNoSeriousViolations(page, browserName);
  await relink.focus();
  await page.keyboard.press("Enter");
  const ask = question(page, "Relink sensor.csv?");
  await expect(ask).toContainText(
    "This file has changed since the project was saved. It has 4 rows now; the project recorded 3. The number of rows has changed.",
  );
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await expectNoSeriousViolations(page, browserName);
  await page.keyboard.press("Enter");
  await expect(relink).toBeFocused();
  expect(await mock(page, "commands")).not.toContain("dataset_relink");
  await run(page, "Check and relink linked data");
  const pick = page.getByRole("dialog", {
    name: "Check and relink linked data",
  });
  await pick.getByRole("row", { name: "sensor.csv" }).focus();
  await page.keyboard.press("Enter");
  await ask.getByRole("button", { name: "Relink" }).focus();
  await page.keyboard.press("Enter");
  await expect(relink).toHaveCount(0);
  await expect(region(page)).toContainText("Unsaved changes");
  await expect
    .poll(async () => (await said()).at(-1))
    .toContain("sensor.csv is relinked.");
  // The note about it has gone with it.
  await expect(region(page)).not.toContainText("has changed since");
});

test("rfc_0008_unchanged_linked_data_that_is_read_differently_is_not_called_changed", async ({
  page,
  browserName,
}) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_RELINK_REASON__", "readDifferently");
  });
  await start(page);
  await openFile(page, "C:/work/unavailable.sonarithm");
  await expect(region(page)).toContainText(
    "The linked data sensor.csv has not changed, but no longer matches the project, because this version of SONARITHM reads it differently",
  );
  const relink = region(page).getByRole("button", {
    name: "Check and relink this file",
  });
  await relink.focus();
  await page.keyboard.press("Enter");
  const ask = question(page, "Relink sensor.csv?");
  await expect(ask).toContainText(
    "This file has not changed since the project was saved, but this version of SONARITHM reads it differently. It has 3 rows now; the project recorded 3.",
  );
  await expect(ask).not.toContainText("has changed");
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await expectNoSeriousViolations(page, browserName);
  await ask.getByRole("button", { name: "Relink" }).focus();
  await page.keyboard.press("Enter");
  await expect(relink).toHaveCount(0);
  await expect(region(page)).toContainText("Unsaved changes");
});

test("rfc_0008_a_missing_file_that_is_back_unchanged_is_said_to_be_so", async ({
  page,
  browserName,
}) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_RELINK_REASON__", "unchanged");
  });
  await start(page);
  await openFile(page, "C:/work/unavailable.sonarithm");
  await expect(region(page)).toContainText(
    "The linked data sensor.csv is missing, so it is unavailable.",
  );
  const relink = region(page).getByRole("button", {
    name: "Check and relink this file",
  });
  await relink.focus();
  await page.keyboard.press("Enter");
  const ask = question(page, "Relink sensor.csv?");
  // Nothing in the question suggests that the data is other than it was.
  await expect(ask.locator("p")).toHaveText([
    "This file is back, and it has not changed since the project was saved. It has 3 rows.",
    "If you relink it, SONARITHM uses the file again. Save the project to keep the link, or close it without saving to undo.",
  ]);
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await expectNoSeriousViolations(page, browserName);
  await ask.getByRole("button", { name: "Relink" }).focus();
  await page.keyboard.press("Enter");
  await expect(relink).toHaveCount(0);
  await expect(region(page)).not.toContainText("is missing");
});
