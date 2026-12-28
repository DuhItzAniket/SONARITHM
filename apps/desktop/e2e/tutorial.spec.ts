// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The tutorial's frame (B07-T01 part 2; ADR-0017 "The tutorial"): offered in the Project
// region, done in the app's own controls by keyboard alone, left and continued, and never
// taken for the person's work.
import type { Settings } from "@sonarithm/ipc";
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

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
const log = (page: Page, text: string) =>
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

/** Runs a command from the palette, by keyboard. */
async function run(page: Page, name: string) {
  const apple = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${apple ? "Meta" : "Control"}+Shift+P`);
  const palette = page.getByRole("dialog", { name: "Command palette" });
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
  for (let i = 0; i < 12; i += 1) {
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
  await expect(title("Step 1 of 3: A comfortable level")).toBeFocused();
  await expect(project(page).getByRole("heading", { level: 3 })).toHaveText(
    "Tutorial",
  );
  expect(await stored(page)).toEqual({ state: "running", step: "level" });
  await page.getByRole("tab", { name: "Announcements" }).click();
  await expect(log(page, "Step 1 of 3: A comfortable level.")).toHaveCount(1);
  await run(page, "Go to the tutorial");
  await expect(title("Step 1 of 3: A comfortable level")).toBeFocused();

  await press(page, "Softer");
  await expect(
    panel(page).getByRole("button", { name: "Softer" }),
  ).toBeFocused();
  await press(page, "This level is right");
  await expect(title("Step 2 of 3: Start and stop")).toBeFocused();

  // The step is done with the app's own keys, from anywhere, and the focus stays.
  await page.keyboard.press("Control+Shift+Space");
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  await page.keyboard.press("Control+.");
  await expect(title("Step 3 of 3: Your own data")).toBeVisible();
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
    panel(page).getByRole("heading", { name: "Step 1 of 3" }),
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
    panel(page).getByRole("heading", { name: "Step 2 of 3: Start and stop" }),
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
      name: "Continue the tutorial, step 2 of 3",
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
    .getByRole("button", { name: "Continue the tutorial, step 1 of 3" })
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
    "The volume starts low. To change it, press Ctrl+Shift+P and choose Louder or Softer.";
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

test("b07_t01_the_offer_and_the_tab_have_no_serious_violations", async ({
  page,
}) => {
  await start(page);
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Enter");
  await expect(panel(page)).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);
});
