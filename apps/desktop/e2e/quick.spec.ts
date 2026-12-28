// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// "Choose what to hear" (11 §1; keyboard §5.15): from an opened file or function to its
// sound by keyboard alone. The mock host refuses to play or explore before a compile, as
// the app core does (SNR-APP-004, SNR-APP-090), so these tests cannot skip that step.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { startListening } from "./live.ts";

const TITLE = "Choose what to hear";
const NEXT_STEP = 'To hear it, use "Choose what to hear" in the File menu.';

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/** The latest spoken text; the palette's count can still be joined in front of it. */
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const dialog = (page: Page) => page.getByRole("dialog", { name: TITLE });
const make = (page: Page) =>
  dialog(page).getByRole("button", { name: "Make the sound" });
const play = (page: Page) =>
  page
    .getByRole("toolbar", { name: "Transport" })
    .getByRole("button", { name: "Play" });
const explorer = (page: Page) =>
  page.getByRole("application", { name: /^Chart explorer/ });

const commands = (page: Page) =>
  page.evaluate(() =>
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as { commands(): string[] }
    ).commands(),
  );
const specText = (page: Page) =>
  page.evaluate(() =>
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as { specText(): string | null }
    ).specText(),
  );

/** Runs a palette command by its name. */
async function run(page: Page, name: string): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(name);
  await page.keyboard.press("Enter");
}

/**
 * Opens the file at `path` with the keyboard, and waits until the closed dialog has given
 * the focus back: it does so a frame later, which would take it from whatever comes next.
 */
async function openFile(page: Page, path: string): Promise<void> {
  await expect(page.locator("*:focus")).toHaveCount(1);
  const before = await page.evaluateHandle(() => document.activeElement);
  await page.keyboard.press(`${await primary(page)}+O`);
  const open = page.getByRole("dialog", {
    name: "Open a project, data or chart file",
  });
  await expect(open.getByRole("textbox", { name: "File" })).toBeFocused();
  await page.keyboard.type(path);
  await page.keyboard.press("Enter");
  await expect(open).toHaveCount(0);
  await expect
    .poll(() => before.evaluate((el) => el === document.activeElement))
    .toBe(true);
}

/** Opens `cos(x)` with "New function…". */
async function openFunction(page: Page): Promise<void> {
  await run(page, "New function");
  const open = page.getByRole("dialog", { name: "New function" });
  await expect(open.getByRole("textbox", { name: "Expression" })).toBeFocused();
  await page.keyboard.type("cos(x)");
  await page.keyboard.press("Enter");
  await expect(open).toHaveCount(0);
}

async function start(page: Page): Promise<void> {
  await page.goto("/e2e.html");
  await expect(
    page
      .getByRole("tabpanel", { name: "Plot" })
      .locator('[data-state="ready"]', { hasText: "No dataset is open." }),
  ).toBeVisible();
}

test("a_csv_is_opened_chosen_from_and_played_by_keyboard_alone", async ({
  page,
}) => {
  await start(page);
  await openFile(page, "C:/Users/someone/temps.csv");
  // What was opened, and what to do next, once and without the folder.
  await expect(polite(page)).toContainText("temps.csv opened: 3 rows.");
  await expect(polite(page)).toContainText(NEXT_STEP);
  await expect(polite(page)).not.toContainText("someone");
  await expect(explorer(page)).toHaveAccessibleDescription(
    "Nothing to explore yet. Choose what to hear first.",
  );

  // The File menu, where the message sends people.
  await page.getByRole("button", { name: "File", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menu")).toBeVisible();
  await page.keyboard.type("Choose");
  await expect(
    page.getByRole("menuitem", { name: "Choose what to hear…" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");

  // The focus is on the button that makes the sound, and it says what it will do.
  await expect(make(page)).toBeFocused();
  await expect(make(page)).toHaveAccessibleDescription(
    "Plays temperature along time, from temps.csv.",
  );
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(polite(page)).toContainText(
    "Ready to play: temperature, 12.5 seconds.",
  );
  const sent = await commands(page);
  expect(sent.lastIndexOf("compile")).toBeGreaterThan(
    sent.lastIndexOf("spec_quick"),
  );
  expect(sent).not.toContain("spec_set");

  // The explorer moves on the data, and the play key plays it.
  await run(page, "Go to the chart explorer");
  await expect(explorer(page)).toBeFocused();
  await expect(explorer(page)).toHaveAccessibleDescription(
    "Arrow keys move through the chart. Press F1 for help.",
  );
  await page.keyboard.press("ArrowRight");
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (
            Reflect.get(window, "__SONARITHM_MOCK__") as {
              cursor(): { row: number | null };
            }
          ).cursor().row,
      ),
    )
    .toBe(1);
  await page.keyboard.press(`${await primary(page)}+Shift+Space`);
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);
});

test("a11y_18_play_says_why_it_does_nothing_and_what_to_do", async ({
  page,
}) => {
  await start(page);
  // Reachable, unavailable, and with its reason: a disabled button could not be reached.
  await play(page).focus();
  await expect(play(page)).toBeFocused();
  await expect(play(page)).toHaveAttribute("aria-disabled", "true");
  await expect(play(page)).toHaveAccessibleDescription(
    "Nothing to play yet. Open a file first.",
  );
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "Nothing to play yet. Open a file first.",
  );
  await openFile(page, "C:/data/temps.csv");
  const reason =
    'Nothing to play yet. Use "Choose what to hear" in the File menu.';
  await expect(play(page)).toHaveAccessibleDescription(reason);
  await run(page, "Play or pause");
  await expect(polite(page)).toContainText(reason);
  expect(await commands(page)).not.toContain("transport_play");
  // The explorer's keys answer too, instead of silence.
  await explorer(page).focus();
  for (const key of ["ArrowRight", "w"]) {
    await run(page, "Speech on or off");
    await expect(polite(page)).toHaveText(/Speech o(n|ff)$/);
    await explorer(page).focus();
    await page.keyboard.press(key);
    await expect(polite(page)).toContainText(
      "Nothing to explore yet. Choose what to hear first.",
    );
  }
});

test("t_18_a_function_is_chosen_and_its_critical_points_are_reached", async ({
  page,
}) => {
  await start(page);
  await openFunction(page);
  await expect(polite(page)).toHaveText(
    /f\(x\) = cos\(x\) from .*To hear it, use "Choose what to hear" in the File menu\.$/,
  );
  await run(page, TITLE);
  await expect(make(page)).toBeFocused();
  await expect(make(page)).toHaveAccessibleDescription(
    "Plays y along x, from f(x) = cos(x).",
  );
  // The slope instead: the fields are before the button, and the description follows.
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Shift+Tab");
  const value = dialog(page).getByRole("button", { name: /Value/ });
  await expect(value).toBeFocused();
  const pick = async (key: string, field: string) => {
    await page.keyboard.press("Enter");
    const list = page.getByRole("listbox");
    await expect(list.getByRole("option", { selected: true })).toBeFocused();
    await page.keyboard.press(key);
    await expect(
      list.getByRole("option", { name: field, exact: true }),
    ).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(list).toHaveCount(0);
    await expect(value).toBeFocused();
  };
  await pick("ArrowDown", "dy");
  await expect(make(page)).toHaveAccessibleDescription(
    "Plays dy along x, from f(x) = cos(x).",
  );
  // x as the value cannot also be the x axis, so that moves to another field.
  await pick("Home", "x");
  await expect(make(page)).toHaveAccessibleDescription(
    "Plays x along y, from f(x) = cos(x).",
  );
  expect(await seriousViolations(page)).toEqual([]);
  // Escape changes nothing; opened again, the choices start again.
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  expect(await specText(page)).toBeNull();
  await run(page, TITLE);
  await expect(make(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("Ready to play: y, 12.5 seconds.");
  await explorer(page).focus();
  await page.keyboard.press("n");
  await expect(polite(page)).toContainText("zero at x = -1");
});

test("a_table_with_nothing_to_hear_says_so_when_opened_and_in_the_dialog", async ({
  page,
}) => {
  await start(page);
  const none =
    "Nothing in names.csv can be heard: it has no field with numbers.";
  await openFile(page, "C:/data/names.csv");
  await expect(polite(page)).toContainText(`names.csv opened: 3 rows. ${none}`);
  await run(page, TITLE);
  const close = dialog(page).getByRole("button", { name: "Close" });
  await expect(close).toBeFocused();
  await expect(close).toHaveAccessibleDescription(none);
  await expect(make(page)).toHaveCount(0);
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  // One column of numbers has nothing to be played along (`spec_quick` refuses it).
  await openFile(page, "C:/data/sales.csv");
  await expect(polite(page)).toContainText(
    "Only sales in sales.csv holds numbers. A second field with numbers or dates is needed to play it along.",
  );
  expect(await commands(page)).not.toContain("spec_quick");
});

test("without_data_the_dialog_says_to_open_some", async ({ page }) => {
  await start(page);
  await run(page, TITLE);
  await expect(
    dialog(page).getByRole("button", { name: "Close" }),
  ).toHaveAccessibleDescription(
    "No data is open yet. Open a data file or make a new function first.",
  );
});

test("replacing_a_spec_is_stated_first_and_is_one_undo", async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 50 });
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  });
  await page.goto("/e2e.html");
  await expect(explorer(page)).toBeVisible();
  const before = await specText(page);
  expect(before).not.toBeNull();
  // A second file: the keys still explore the first, and the hint says so.
  await openFile(page, "C:/data/temps.csv");
  await expect(explorer(page)).toHaveAccessibleDescription(
    "The arrow keys explore the data that plays now, not temps.csv. Choose what to hear to change that.",
  );
  // So does "Find a value", which names what it searches (keyboard §5.18).
  await explorer(page).focus();
  await page.keyboard.press(`${await primary(page)}+F`);
  const value = page
    .getByRole("dialog", { name: "Find a value" })
    .getByRole("textbox", { name: "Value" });
  await expect(value).toBeFocused();
  await expect(value).toHaveAccessibleDescription(
    "This searches Readings, the data that plays now.",
  );
  await page.keyboard.press("Escape");
  await expect(explorer(page)).toBeFocused();
  await run(page, TITLE);
  await expect(make(page)).toHaveAccessibleDescription(
    "Plays temperature along time, from temps.csv. This replaces the project's spec; Undo brings the old spec back.",
  );
  await page.keyboard.press("Enter");
  await expect(polite(page)).toHaveText(/Ready to play: temperature/);
  expect(await specText(page)).toContain('"id": "d2"');
  await expect(explorer(page)).toHaveAccessibleDescription(
    "Arrow keys move through the chart. Press F1 for help.",
  );
  await run(page, "Undo");
  await expect.poll(() => specText(page)).toBe(before);
});

test("sdr_36_a_changed_mode_is_stated_before_and_said_after", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 50 });
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  });
  await page.goto("/e2e.html");
  await expect(explorer(page)).toBeVisible();
  await run(page, "Presentation mode");
  await expect(page.getByTestId("mode-status")).toHaveText(/Presentation/);
  await run(page, TITLE);
  await expect(make(page)).toHaveAccessibleDescription(
    "Plays temperature along time, from Readings. This replaces the project's spec; Undo brings the old spec back. This also changes the mode from Presentation to Analysis.",
  );
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByTestId("mode-status")).toHaveText(/Analysis/);
  const log = page.getByRole("log", { name: "Announcements" });
  await expect(log).toContainText("Analysis mode.");
  await expect(log).toContainText("Ready to play: temperature");
});

test("b03_t09_with_speech_off_the_result_is_only_logged_but_a_failure_is_said", async ({
  page,
}) => {
  await start(page);
  await openFile(page, "C:/data/temps.csv");
  await run(page, "Speech on or off");
  // The palette's own count can still be waiting before it.
  await expect(polite(page)).toHaveText(/Speech off$/);
  await run(page, TITLE);
  await expect(make(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  const log = page.getByRole("log", { name: "Announcements" });
  await expect(log).toContainText("Ready to play: temperature, 12.5 seconds.");
  await expect(polite(page)).not.toContainText("Ready to play");
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_ERROR__", 1);
  });
  await run(page, TITLE);
  await expect(make(page)).toBeFocused();
  const before = await specText(page);
  await page.keyboard.press("Enter");
  // An alert is read whatever Speech is; the dialog keeps the choice and the focus.
  await expect(dialog(page).getByRole("alert")).toHaveText(
    /The sound could not be made, and nothing was changed\. The log scale has a value/,
  );
  await expect(make(page)).toBeFocused();
  expect(await specText(page)).toBe(before);
});

test("f_309_a_first_sound_never_says_that_it_replaces_one", async ({
  page,
}) => {
  await start(page);
  await openFile(page, "C:/data/temps.csv");
  await run(page, TITLE);
  await expect(make(page)).toBeFocused();
  // All that the button is described by until the dialog has gone.
  await page.evaluate(() => {
    const button = document.activeElement;
    const summary = document.getElementById(
      button?.getAttribute("aria-describedby") ?? "",
    );
    const texts = [summary?.textContent ?? ""];
    Reflect.set(window, "texts", texts);
    if (summary !== null)
      new MutationObserver(() => {
        texts.push(summary.textContent);
      }).observe(summary, {
        characterData: true,
        childList: true,
        subtree: true,
      });
  });
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  const texts = await page.evaluate(
    () => Reflect.get(window, "texts") as string[],
  );
  expect(texts[0]).toMatch(/^Plays temperature along /);
  expect(texts.filter((text) => text.includes("replaces"))).toEqual([]);
});

test("a_failure_keeps_the_dialog_and_another_try_works", async ({ page }) => {
  await start(page);
  await openFile(page, "C:/data/temps.csv");
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_ERROR__", 1);
  });
  await run(page, TITLE);
  await expect(make(page)).toBeFocused();
  await page.keyboard.press("Enter");
  const alert = dialog(page).getByRole("alert");
  await expect(alert).toContainText("nothing was changed");
  // The warning sign is drawn, and not read (F-309).
  expect(await alert.ariaSnapshot()).not.toContain("⚠");
  expect(
    await alert.evaluate((e) => getComputedStyle(e, "::before").content),
  ).toContain("⚠");
  // Plain words: no code, and none of the spec's own terms from Apply.
  await expect(alert).not.toContainText(/SNR-|Spec applied/);
  await expect(make(page)).toBeFocused();
  expect(await specText(page)).toBeNull();
  expect(await seriousViolations(page)).toEqual([]);
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_ERROR__", 0);
  });
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(polite(page)).toContainText("Ready to play: temperature");
});

test("columns_are_offered_and_said_by_the_names_the_file_gives_them", async ({
  page,
}) => {
  await start(page);
  await openFile(page, "C:/data/rooms.csv");
  const names = ["Temp (°C)", "co2 ppm", "2nd", "温度", "column_6"];
  for (const name of names) {
    await run(page, TITLE);
    await expect(make(page)).toBeFocused();
    for (let i = 0; i < 3; i++) await page.keyboard.press("Shift+Tab");
    const value = dialog(page).getByRole("button", { name: /Value/ });
    await expect(value).toBeFocused();
    await page.keyboard.press("Enter");
    const list = page.getByRole("listbox");
    await expect(list.getByRole("option", { selected: true })).toBeFocused();
    // Each once, by its name; the unit is not said twice.
    expect(await list.getByRole("option").allTextContents()).toEqual(names);
    await page.keyboard.press("Home");
    for (let i = 0; i < names.indexOf(name); i++) {
      await page.keyboard.press("ArrowDown");
    }
    await expect(list.getByRole("option", { name, exact: true })).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(list).toHaveCount(0);
    await expect(value).toBeFocused();
    await expect(make(page)).toHaveAccessibleDescription(
      new RegExp(
        `^Plays ${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} along time, from rooms`,
      ),
    );
    for (let i = 0; i < 3; i++) await page.keyboard.press("Tab");
    await expect(make(page)).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(dialog(page)).toHaveCount(0);
    await expect(polite(page)).toContainText(`Ready to play: ${name}, `);
  }
});

for (const [place, open] of [
  ["Spec tab", (page: Page) => page.getByRole("tab", { name: "Spec" }).click()],
  ["Inspector", () => Promise.resolve()],
  ["Plot tab", () => Promise.resolve()],
] as const) {
  test(`kb_05_the_button_in_the_${place.toLowerCase().replace(" ", "_")}_opens_it_and_the_focus_goes_on_to_play`, async ({
    page,
  }) => {
    await start(page);
    await openFile(page, "C:/data/temps.csv");
    await open(page);
    const within =
      place === "Inspector"
        ? page.getByRole("complementary", { name: "Inspector" })
        : page.getByRole("tabpanel", { name: place.replace(" tab", "") });
    const button = within.getByRole("button", { name: "Choose what to hear…" });
    await button.focus();
    await page.keyboard.press("Enter");
    // Cancelled, the focus returns to the button; the spec stays unmade.
    await expect(make(page)).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(button).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(make(page)).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(button).toHaveCount(0);
    // The button has done its work and gone; Play is what comes next (KB-05).
    await expect(play(page)).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("button", { name: "Pause" })).toBeFocused();
  });
}

test("f_329_make_the_sound_goes_on_to_play_also_when_loop_was_used", async ({
  page,
}) => {
  await start(page);
  await openFile(page, "C:/data/temps.csv");
  const button = page
    .getByRole("complementary", { name: "Inspector" })
    .getByRole("button", { name: "Choose what to hear…" });
  await button.focus();
  await page.keyboard.press("Enter");
  await expect(make(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(play(page)).toBeFocused();
  const loop = page
    .getByRole("toolbar", { name: "Transport" })
    .getByRole("button", { name: "Loop" });
  await loop.focus();
  await page.keyboard.press("Enter");
  // Without the spec, the button in the Inspector is there again.
  await run(page, "Undo");
  await expect(loop).toBeFocused();
  await button.focus();
  await page.keyboard.press("Enter");
  await expect(make(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(button).toHaveCount(0);
  await expect(play(page)).toBeFocused();
});

const ENDS = "You will stop hearing the live stream.";
const live = (page: Page) =>
  page.evaluate(
    () =>
      (
        Reflect.get(window, "__SONARITHM_MOCK__") as {
          transport(): { live: boolean };
        }
      ).transport().live,
  );

test("listen_live_choosing_another_sound_says_first_that_it_ends_the_listening", async ({
  page,
}) => {
  await start(page);
  await openFile(page, "C:/data/temps.csv");
  await run(page, TITLE);
  await expect(make(page)).toBeFocused();
  await expect(make(page)).not.toHaveAccessibleDescription(
    new RegExp(ENDS, "u"),
  );
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await startListening(page);
  await run(page, TITLE);
  await expect(make(page)).toBeFocused();
  await expect(make(page)).toHaveAccessibleDescription(
    `Plays temperature along time, from temps.csv. This replaces the project's spec; Undo brings the old spec back. ${ENDS} This also changes the mode from Monitoring to Analysis.`,
  );
  // Only the choice ends it, not the dialog.
  expect(await live(page)).toBe(true);
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(polite(page)).toContainText("Ready to play: temperature");
  expect(await live(page)).toBe(false);
});

test("listen_live_a_choice_that_fails_says_that_the_listening_has_ended", async ({
  page,
}) => {
  await start(page);
  await openFile(page, "C:/data/temps.csv");
  await startListening(page);
  const before = await specText(page);
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_ERROR__", 1);
  });
  await run(page, TITLE);
  await expect(make(page)).toBeFocused();
  await page.keyboard.press("Enter");
  const alert = dialog(page).getByRole("alert");
  await expect(alert).toHaveText(
    "The sound could not be made, and you no longer hear the live stream. The spec was not changed. The log scale has a value that is not above zero.",
  );
  await expect(make(page)).toBeFocused();
  // There is no listening left to end.
  await expect(make(page)).not.toHaveAccessibleDescription(
    new RegExp(ENDS, "u"),
  );
  expect(await specText(page)).toBe(before);
  expect(await live(page)).toBe(false);
  expect(await seriousViolations(page)).toEqual([]);
  // Another try fails as it does without a stream.
  await page.keyboard.press("Enter");
  await expect(alert).toContainText("nothing was changed");
});
