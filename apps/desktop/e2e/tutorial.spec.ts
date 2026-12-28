// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The tutorial's frame (B07-T01 part 2; ADR-0017 "The tutorial"): offered in the Project
// region, done in the app's own controls by keyboard alone, left and continued, and never
// taken for the person's work.
import type { Settings } from "@sonarithm/ipc";
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { openPalette } from "./command-palette.ts";

interface Host {
  settings(): Settings;
  loadScore(durationS: number): void;
  emit(event: unknown): void;
  requestClose(): void;
  closing(): string[];
}

const project = (page: Page) =>
  page.getByRole("navigation", { name: "Project" });
const offer = (page: Page) =>
  project(page).getByRole("region", { name: "Tutorial" });
const panel = (page: Page) => page.getByRole("tabpanel", { name: "Tutorial" });
const log = (page: Page, text: string | RegExp) =>
  page
    .getByRole("log", { name: "Announcements" })
    .getByRole("listitem")
    .filter({ hasText: text });
const stored = (page: Page) =>
  page.evaluate(
    () =>
      (Reflect.get(window, "__SONARITHM_MOCK__") as Host).settings().tutorial,
  );

async function start(
  page: Page,
  tutorial: Settings["tutorial"] = { state: "new", step: null },
  more: Record<string, unknown> = {},
) {
  await page.addInitScript(
    (set) => {
      for (const [name, value] of Object.entries(set)) {
        Reflect.set(window, name, value);
      }
    },
    { __SONARITHM_MOCK_TUTORIAL__: tutorial, ...more },
  );
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("main").getByText("No dataset is open."),
  ).toBeVisible();
}

/**
 * Presses a chord with the primary key of the browser that runs the test: WebKit has a Mac's
 * user agent, so the app's bindings have Cmd there.
 */
async function primary(page: Page, chord: string) {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+${chord}`);
}

/** Runs a command from the palette, by keyboard. */
async function run(page: Page, name: string) {
  const palette = await openPalette(page);
  await palette.getByRole("searchbox").fill(name);
  await expect(
    palette.getByRole("menuitem").filter({ hasText: name }).first(),
  ).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(palette).toBeHidden();
}

/** Tab to the button `name` in the Tutorial tab, then press it. */
async function press(page: Page, name: string) {
  const button = panel(page).getByRole("button", { name, exact: true });
  for (let i = 0; i < 16; i += 1) {
    if (await button.evaluate((el) => el === document.activeElement)) break;
    await page.keyboard.press("Tab");
  }
  await expect(button).toBeFocused();
  await page.keyboard.press("Enter");
}

test("b07_t01_the_tutorial_is_done_from_the_offer_to_the_end_by_keyboard", async ({
  page,
}) => {
  await start(page);
  // The start lands on it, without a dialog and without a word (DL-P01).
  const begin = offer(page).getByRole("button", { name: "Start the tutorial" });
  await expect(begin).toBeFocused();
  await expect(log(page, "tutorial")).toHaveCount(0);
  await page.keyboard.press("Enter");

  await expect(offer(page)).toBeHidden();
  const title = (text: string) =>
    panel(page).getByRole("heading", { name: text });
  await expect(title("Step 1 of 7: A comfortable level")).toBeFocused();
  await expect(project(page).getByRole("heading", { level: 3 })).toHaveText(
    "Tutorial",
  );
  expect(await stored(page)).toEqual({ state: "running", step: "level" });
  await page.getByRole("tab", { name: "Announcements" }).click();
  await expect(log(page, "Step 1 of 7: A comfortable level.")).toHaveCount(1);
  await run(page, "Go to the tutorial");
  await expect(title("Step 1 of 7: A comfortable level")).toBeFocused();

  await press(page, "Softer");
  await expect(
    panel(page).getByRole("button", { name: "Softer" }),
  ).toBeFocused();
  await press(page, "This level is right");
  await expect(title("Step 2 of 7: Start and stop")).toBeFocused();

  // The step is done with the app's own keys, from anywhere, and the focus stays.
  await primary(page, "Shift+Space");
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  await primary(page, ".");
  await expect(title("Step 3 of 7: High is more")).toBeVisible();
  // Practice has tests of its own.
  await press(page, "Skip this step");
  await expect(title("Step 4 of 7: Read a value")).toBeVisible();
  // The button is there in this step too, so it keeps the focus.
  await expect(
    panel(page).getByRole("button", { name: "Skip this step" }),
  ).toBeFocused();
  for (const next of [
    "Step 5 of 7: Move through the chart",
    "Step 6 of 7: Ask the chart",
    "Step 7 of 7: Your own data",
  ]) {
    await press(page, "Skip this step");
    await expect(title(next)).toBeVisible();
  }
  expect(await stored(page)).toEqual({ state: "running", step: "yourData" });

  await press(page, "Finish");
  await expect(title("Tutorial")).toBeFocused();
  expect(await stored(page)).toEqual({ state: "finished", step: null });
  await expect(offer(page)).toBeHidden();
});

test("b07_t01_end_for_now_is_kept_and_continue_begins_the_same_step", async ({
  page,
}) => {
  await start(page);
  await run(page, "Start the tutorial from its first step");
  await expect(panel(page)).toBeVisible();
  await run(page, "Go to the tutorial");
  await expect(
    panel(page).getByRole("heading", { name: "Step 1 of 7" }),
  ).toBeFocused();
  await press(page, "This level is right");
  await press(page, "End for now");
  expect(await stored(page)).toEqual({ state: "ended", step: "startStop" });
  await expect(offer(page)).toBeHidden();
  await expect(
    panel(page).getByRole("heading", { name: "Tutorial" }),
  ).toBeFocused();
  await run(page, "Continue the tutorial");
  await expect(
    panel(page).getByRole("heading", { name: "Step 2 of 7: Start and stop" }),
  ).toBeVisible();
  await page.getByRole("tab", { name: "Announcements" }).click();
  await expect(log(page, "The tutorial has ended for now.")).toHaveCount(1);
});

test("b07_t01_a_window_closed_in_a_step_offers_to_continue", async ({
  page,
}) => {
  await start(page, { state: "running", step: "startStop" });
  // No data is opened and nothing is said by itself.
  await expect(log(page, "Step")).toHaveCount(0);
  await expect(
    offer(page).getByRole("button", {
      name: "Continue the tutorial, step 2 of 7",
    }),
  ).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(
    offer(page).getByRole("button", { name: "Do not offer again" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(offer(page)).toBeHidden();
  await expect(log(page, "The tutorial is not offered again.")).toHaveCount(1);
  expect(await stored(page)).toEqual({ state: "ended", step: "startStop" });
  await expect(page.locator("body")).not.toBeFocused();
});

test("b07_t01_the_window_closes_in_a_step_without_a_question", async ({
  page,
}) => {
  await start(page);
  await page.keyboard.press("Enter");
  await expect(panel(page)).toBeVisible();
  await page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as Host).requestClose();
  });
  await expect
    .poll(() =>
      page.evaluate(() =>
        (Reflect.get(window, "__SONARITHM_MOCK__") as Host).closing(),
      ),
    )
    .toEqual(["asking", "close"]);
});

test("b07_t01_unsaved_work_is_asked_about_before_the_tutorial", async ({
  page,
}) => {
  await start(page, undefined, {
    __SONARITHM_MOCK_RECOVERY__: [{ id: 1, modifiedS: 1_798_000_000 }],
  });
  await project(page)
    .getByRole("button", { name: /^Recover the work/ })
    .click();
  await expect(project(page).getByText("Unsaved changes")).toBeVisible();
  await offer(page).getByRole("button", { name: "Start the tutorial" }).click();
  const question = page.getByRole("alertdialog").or(page.getByRole("dialog"));
  await expect(question).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(question).toBeHidden();
  await expect(offer(page)).toBeVisible();
  expect(await stored(page)).toEqual({ state: "new", step: null });
});

test("b07_t01_a_file_opened_in_a_step_makes_the_tutorial_wait", async ({
  page,
}) => {
  await start(page);
  await page.keyboard.press("Enter");
  await expect(panel(page)).toBeVisible();
  await page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as Host).emit({
      event: "files_dropped",
      paths: ["C:/data/own.csv"],
    });
  });
  await expect(panel(page).getByText("The tutorial is waiting.")).toBeVisible();
  // Its data is not in the person's project.
  await expect(project(page).getByText("own.csv").first()).toBeVisible();
  await expect(project(page).getByText("Made-up temperatures")).toHaveCount(0);
  await panel(page)
    .getByRole("button", { name: "Continue the tutorial, step 1 of 7" })
    .click();
  await expect(panel(page).getByText("The tutorial is waiting.")).toBeHidden();
});

test("hs_03_the_first_sound_is_followed_by_how_to_make_it_louder_once", async ({
  page,
}) => {
  await start(
    page,
    { state: "ended", step: null },
    { __SONARITHM_MOCK_FIRST_START__: true },
  );
  await page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as Host).loadScore(4);
  });
  const hint =
    /The volume starts low\. To change it, press (Ctrl\+Shift|Shift\+Cmd)\+P and choose Louder or Softer\./;
  const play = page.getByRole("button", { name: "Play", exact: true });
  await play.click();
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  await expect(log(page, hint)).toHaveCount(0);
  await page.getByRole("button", { name: "Pause" }).click();
  await expect(log(page, hint)).toHaveCount(1);
  await play.click();
  await page.getByRole("button", { name: "Pause" }).click();
  await run(page, "Louder");
  await expect(log(page, "Volume -18 decibels")).toHaveCount(1);
  await expect(log(page, hint)).toHaveCount(1);
});

/** Makes the first round of a step the one of seed 7. */
async function seeded(page: Page) {
  await page.addInitScript(() => {
    const real = crypto.getRandomValues.bind(crypto);
    crypto.getRandomValues = <T extends ArrayBufferView | null>(
      array: T,
    ): T => {
      if (array instanceof Uint32Array && array.length === 1) {
        array[0] = 7;
        return array;
      }
      return real(array as never);
    };
  });
}

test("b07_t01_a_value_is_answered_and_told_by_keyboard", async ({ page }) => {
  await seeded(page);
  await start(page, { state: "running", step: "readValue" });
  await page.keyboard.press("Enter");
  const tab = panel(page);
  await expect(
    tab.getByRole("heading", { name: "Step 4 of 7: Read a value" }),
  ).toBeFocused();
  await expect(tab.getByText("Round 1 of 5")).toBeVisible();
  const question = "About how many degrees is it in month 10?";
  await expect(tab.getByText(question)).toBeVisible();
  const field = tab.getByRole("textbox", { name: "Degrees in month 10" });
  await page.keyboard.press("Tab");
  await expect(field).toBeFocused();

  // The app's own keys play the data from the field, and nothing is typed by them.
  await primary(page, "Shift+Space");
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  await primary(page, ".");
  await expect(field).toHaveValue("");

  // What cannot be read is asked again, and the text stays for correcting.
  await page.keyboard.type("warm");
  await page.keyboard.press("Enter");
  await expect(
    tab.getByText(`${question} Type one number, such as 12 or 12.5.`),
  ).toBeVisible();
  await expect(field).toBeFocused();
  await expect(field).toHaveValue("warm");

  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("11,5 degrees");
  await page.keyboard.press("Enter");
  const told = "It was 13 degrees. You said 11.5.";
  await expect(tab.getByText(told)).toBeVisible();
  // The focus stays, and Enter again answers nothing more.
  await expect(field).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(tab.getByText(told)).toBeVisible();

  // The next round: other data, another month, and the focus goes to its field.
  await press(page, "Next one");
  await expect(tab.getByText("Round 2 of 5")).toBeVisible();
  const next = tab.getByRole("textbox", { name: "Degrees in month 6" });
  await expect(next).toBeFocused();
  await expect(next).toHaveValue("");
  await page.keyboard.type("20");
  await press(page, "Answer");
  await expect(tab.getByText("It was 20 degrees, as you said.")).toBeVisible();
  await expect(tab.getByRole("button", { name: "Next one" })).toBeFocused();

  // Where the person is, is stored; how they did is not.
  expect(await stored(page)).toEqual({ state: "running", step: "readValue" });
  await press(page, "Go on");
  await expect(
    tab.getByRole("heading", { name: "Step 5 of 7: Move through the chart" }),
  ).toBeFocused();
  await page.getByRole("tab", { name: "Announcements" }).click();
  await expect(log(page, told)).toHaveCount(1);
  await expect(log(page, "Other data. About how many")).toHaveCount(1);
  // The focus was in the tab, so it did not have to be told where the answer goes.
  await expect(log(page, "Your answer goes into")).toHaveCount(0);
});

test("b07_t01_the_shape_is_answered_by_keyboard_and_is_there_in_words", async ({
  page,
}) => {
  await seeded(page);
  await start(page, { state: "running", step: "highIsMore" });
  await page.keyboard.press("Enter");
  const tab = panel(page);
  await expect(
    tab.getByRole("heading", { name: "Step 3 of 7: High is more" }),
  ).toBeFocused();
  const choice = tab.getByRole("radiogroup", {
    name: "Where is it warmest: at the start, in the middle or at the end?",
  });
  await expect(choice).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);

  // Nothing chosen is no answer.
  await press(page, "Answer");
  await expect(tab.getByText(/Choose one of the three\.$/)).toBeVisible();

  // The words give the answer away, so they are there only when asked for.
  const words = "The sound rises until month 3, and then it falls.";
  await expect(tab.getByText(words)).toBeHidden();
  await press(page, "The sound in words");
  await expect(tab.getByText(words)).toBeVisible();

  await choice.getByRole("radio", { name: "In the middle" }).focus();
  await page.keyboard.press("Space");
  await press(page, "Answer");
  await expect(
    tab.getByText("It was warmest at the start. You said in the middle."),
  ).toBeVisible();
  await expect(tab.getByRole("button", { name: "Go on" })).toBeFocused();
  expect(await seriousViolations(page)).toEqual([]);
});

test("b07_t01_a_file_opened_in_practice_is_not_replaced_by_the_next_step", async ({
  page,
}) => {
  await start(page, { state: "running", step: "highIsMore" });
  await page.keyboard.press("Enter");
  const tab = panel(page);
  await expect(tab.getByRole("radiogroup")).toBeVisible();
  await page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as Host).emit({
      event: "files_dropped",
      paths: ["C:/data/own.csv"],
    });
  });
  await expect(tab.getByText("The tutorial is waiting.")).toBeVisible();
  await expect(tab.getByRole("radiogroup")).toBeHidden();
  await press(page, "Skip this step");
  await expect(
    tab.getByRole("heading", { name: "Step 4 of 7: Read a value" }),
  ).toBeVisible();
  await expect(tab.getByRole("textbox")).toBeHidden();
  await expect(project(page).getByRole("heading", { level: 3 })).not.toHaveText(
    "Tutorial",
  );
});

test("b07_t01_a_held_enter_skips_one_step_and_each_step_is_said", async ({
  page,
}) => {
  await start(page, { state: "running", step: "startStop" });
  await page.keyboard.press("Enter");
  const title = (text: string) =>
    panel(page).getByRole("heading", { name: text });
  await expect(title("Step 2 of 7: Start and stop")).toBeFocused();
  const skip = panel(page).getByRole("button", { name: "Skip this step" });
  await skip.focus();
  // The key repeats while it is held down.
  for (let i = 0; i < 20; i += 1) {
    await page.keyboard.down("Enter");
    await page.waitForTimeout(30);
  }
  await page.keyboard.up("Enter");
  await expect(title("Step 3 of 7: High is more")).toBeVisible();
  // Space, too, and the next step is there only after a key press of its own.
  for (let i = 0; i < 20; i += 1) {
    await page.keyboard.down("Space");
    await page.waitForTimeout(30);
  }
  await page.keyboard.up("Space");
  await expect(title("Step 4 of 7: Read a value")).toBeVisible();
  await expect(skip).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(title("Step 5 of 7: Move through the chart")).toBeVisible();
  expect(await stored(page)).toEqual({ state: "running", step: "move" });
  await page.getByRole("tab", { name: "Announcements" }).click();
  for (const step of [
    "Step 2 of 7: Start and stop.",
    "Step 3 of 7: High is more.",
    "Step 4 of 7: Read a value.",
    "Step 5 of 7: Move through the chart.",
  ]) {
    await expect(log(page, step)).toHaveCount(1);
  }
  await expect(log(page, "Step 6 of 7")).toHaveCount(0);
});

test("b07_t01_the_explorer_is_learned_in_the_explorer_by_keyboard", async ({
  page,
}) => {
  await start(page, { state: "running", step: "move" });
  await page.keyboard.press("Enter");
  const title = (text: string) =>
    panel(page).getByRole("heading", { name: text });
  await expect(title("Step 5 of 7: Move through the chart")).toBeFocused();
  // How a screen reader lets the arrow keys through is in the tab.
  await expect(panel(page).getByText(/focus mode in NVDA/)).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);

  await primary(page, "Shift+C");
  const explorer = page.getByRole("application", {
    name: "Chart explorer, Made-up temperatures",
  });
  await expect(explorer).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  const month =
    "This is one month. Press Right arrow to hear the next ones, until you hear Last.";
  await expect(panel(page).getByText(month)).toBeHidden();
  await page.keyboard.press("ArrowDown");
  await expect(panel(page).getByText(month)).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("End");
  await expect(title("Step 5 of 7: Move through the chart")).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await expect(title("Step 6 of 7: Ask the chart")).toBeVisible();

  // The next step goes on where the person is.
  await expect(explorer).toBeFocused();
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Alt" : "Control"}+ArrowUp`);
  const found = "This is the warmest month. Press W to hear where you are.";
  await expect(panel(page).getByText(found)).toBeVisible();
  await page.keyboard.press("w");
  const go = "To go to month 3, press G, type 3 and press Enter.";
  await expect(panel(page).getByText(go)).toBeVisible();
  await page.keyboard.press("g");
  await expect(page.getByRole("dialog").getByRole("textbox")).toBeFocused();
  await page.keyboard.type("3");
  await page.keyboard.press("Enter");
  await expect(title("Step 7 of 7: Your own data")).toBeVisible();
  await expect(explorer).toBeFocused();
  expect(await stored(page)).toEqual({ state: "running", step: "yourData" });

  // Each part was said once.
  await page.getByRole("tab", { name: "Announcements" }).click();
  for (const text of [month, found, go]) {
    await expect(log(page, text)).toHaveCount(1);
  }
});

test("b07_t01_the_offer_and_the_tab_have_no_serious_violations", async ({
  page,
}) => {
  await start(page);
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Enter");
  await expect(panel(page)).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);
});
