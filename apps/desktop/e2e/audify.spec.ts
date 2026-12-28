// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// From an opened file to its audification by keyboard alone (F-324): the calculator's button,
// the way to it from "Choose what to hear", and Apply, which is heard at once. The mock host
// refuses what the app core refuses: 8 hours of notes, and channels that an audification does
// not take. It reads no file: `hours.csv` stands for ten years of hours, and the numbers of its
// readout are computed here. The app core's own are in crates/sonarithm-app/tests/audify_reach.rs.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { startListening } from "./live.ts";

const TITLE = "Choose what to hear";
const MAKE = "Make an audification";
const DOES = "Plays level as one sound at speed-up k 28,800,000.";
const REPLACES =
  "This replaces the project's spec; Undo brings the old spec back.";

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const log = (page: Page) => page.getByRole("log", { name: "Announcements" });
const inspector = (page: Page) =>
  page.getByRole("complementary", { name: "Inspector" });
const section = (page: Page) =>
  inspector(page).getByRole("button", { name: "Audification calculator" });
const makeButton = (page: Page) =>
  inspector(page).getByRole("button", { name: MAKE });
const applyButton = (page: Page) =>
  inspector(page).getByRole("button", { name: /^Apply k to/ });
const play = (page: Page) =>
  page
    .getByRole("toolbar", { name: "Transport" })
    .getByRole("button", { name: "Play" });

interface Mock {
  specText(): string | null;
  commands(): string[];
  transport(): {
    durationS: number;
    positionS: number;
    status: string;
    loopRange: { startS: number; endS: number } | null;
  };
}
const specText = (page: Page) =>
  page.evaluate(() =>
    (Reflect.get(window, "__SONARITHM_MOCK__") as Mock).specText(),
  );
const commands = (page: Page) =>
  page.evaluate(() =>
    (Reflect.get(window, "__SONARITHM_MOCK__") as Mock).commands(),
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

/** Starts the app and opens the file at `path` with the keyboard. */
async function open(page: Page, path: string): Promise<void> {
  await page.goto("/e2e.html");
  await expect(
    page
      .getByRole("tabpanel", { name: "Plot" })
      .locator('[data-state="ready"]', { hasText: "No dataset is open." }),
  ).toBeVisible();
  await expect(page.locator("*:focus")).toHaveCount(1);
  await openAnother(page, path);
}

/** Opens the file at `path` with the keyboard; the control with the focus may go away. */
async function openFromHere(page: Page, path: string): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+O`);
  const dialog = page.getByRole("dialog", {
    name: "Open a project, data or chart file",
  });
  await expect(dialog.getByRole("textbox", { name: "File" })).toBeFocused();
  await page.keyboard.type(path);
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
}

/** The same from a control that stays, which has the focus again afterwards. */
async function openAnother(page: Page, path: string): Promise<void> {
  const before = await page.evaluateHandle(() => document.activeElement);
  await openFromHere(page, path);
  // The closed dialog gives the focus back a frame later.
  await expect
    .poll(() => before.evaluate((el) => el === document.activeElement))
    .toBe(true);
}

/** Presses Tab until `name` has the focus: every step is one that a person can make. */
async function tabTo(page: Page, name: string): Promise<void> {
  const focused = () =>
    page.evaluate(() => document.activeElement?.textContent.trim() ?? "");
  for (let i = 0; i < 40; i++) {
    if ((await focused()) === name) return;
    await page.keyboard.press("Tab");
  }
  throw new Error(`Tab does not reach ${name}; it is on ${await focused()}`);
}

/** Goes to the Inspector with the keyboard, from wherever the focus is. */
async function toInspector(page: Page): Promise<void> {
  // F6 goes from region to region.
  await expect(async () => {
    await page.keyboard.press("F6");
    expect(
      await inspector(page).evaluate((el) =>
        el.contains(document.activeElement),
      ),
    ).toBe(true);
  }).toPass();
}

/** Opens the calculator with the keyboard, from wherever the focus is. */
async function openCalculator(page: Page): Promise<void> {
  await toInspector(page);
  await tabTo(page, "Audification calculator");
  await expect(section(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(section(page)).toHaveAttribute("aria-expanded", "true");
}

test("f_324_ten_years_of_hours_go_from_the_file_to_an_audification_by_keyboard_alone", async ({
  page,
}) => {
  await open(page, "C:/Users/someone/hours.csv");
  // One note an hour is too long. The dialog says how long, and what can be done from there:
  // it has no pace, so it names none.
  await run(page, TITLE);
  const dialog = page.getByRole("dialog", { name: TITLE });
  await expect(
    dialog.getByRole("button", { name: "Make the sound" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(dialog.getByRole("alert")).toHaveText(
    "The sound could not be made, and nothing was changed. The sound would last 8.1 hours; the longest is 6 hours. Open a file with fewer rows, or hear level as an audification of 11 seconds: the audification calculator in the Inspector makes one.",
  );
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await specText(page)).toBeNull();

  await openCalculator(page);
  await expect(inspector(page).getByRole("definition").first()).toHaveText(
    "10.959 s",
  );
  await tabTo(page, MAKE);
  await expect(makeButton(page)).toBeFocused();
  // It says what it will do before it is pressed. There is no spec that it could replace.
  await expect(makeButton(page)).toHaveAccessibleDescription(DOES);
  expect(await seriousViolations(page)).toEqual([]);
  const sent = (await commands(page)).length;
  await page.keyboard.press("Enter");
  // What happened and how long it is, once; and the focus is on what plays it.
  await expect(polite(page)).toContainText(
    "Ready to play: level as an audification, 11 seconds.",
  );
  await expect(play(page)).toBeFocused();
  await expect(log(page).getByText(/as an audification/)).toHaveCount(1);
  expect(
    (await commands(page))
      .slice(sent)
      .filter((c) => ["spec_set", "spec_quick", "compile"].includes(c)),
  ).toEqual(["spec_set", "compile"]);
  const made = JSON.parse((await specText(page)) ?? "null") as unknown;
  expect(made).toEqual({
    specVersion: "0.4",
    name: "hours.csv",
    data: { source: { kind: "dataset", id: expect.stringMatching(/^d\d$/) } },
    tracks: [{ id: "audification", mark: "audify", audify: { k: 28_800_000 } }],
  });
  // Apply has taken the button's place.
  await expect(makeButton(page)).toHaveCount(0);
  await expect(applyButton(page)).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  // One Undo takes it back, and it can be made again.
  await run(page, "Undo");
  await expect.poll(() => specText(page)).toBeNull();
  await expect(makeButton(page)).toBeVisible();
});

test("f_324_a_spec_that_is_replaced_is_named_before_and_comes_back_with_undo", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 50 });
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  });
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("application", { name: /^Chart explorer/ }),
  ).toBeVisible();
  await run(page, "Presentation mode");
  await expect(page.getByTestId("mode-status")).toHaveText(/Presentation/);
  const before = await specText(page);
  await section(page).focus();
  await page.keyboard.press("Enter");
  await tabTo(page, MAKE);
  await expect(makeButton(page)).toHaveAccessibleDescription(
    `Plays y as one sound at speed-up k 400. ${REPLACES} This also changes the mode from Presentation to Analysis.`,
  );
  await page.keyboard.press("Enter");
  await expect(log(page)).toContainText(
    "Ready to play: y as an audification, 0.025 seconds. The old spec was replaced; Undo brings it back. Very short: it may be heard as a click.",
  );
  await run(page, "Undo");
  await expect.poll(() => specText(page)).toBe(before);
});

test("f_324_an_audification_that_cannot_be_made_leaves_everything_and_says_why_once", async ({
  page,
}) => {
  await open(page, "C:/data/hours.csv");
  await section(page).focus();
  await page.keyboard.press("Enter");
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_ERROR__", 1);
  });
  await tabTo(page, MAKE);
  await page.keyboard.press("Enter");
  const reason =
    "The sound could not be made, and nothing was changed. The log scale has a value that is not above zero.";
  await expect(inspector(page).getByText(reason)).toBeVisible();
  await expect(polite(page)).toContainText(reason);
  await expect(log(page).getByText(reason)).toHaveCount(1);
  await expect(makeButton(page)).toBeFocused();
  expect(await specText(page)).toBeNull();
  expect(await seriousViolations(page)).toEqual([]);
  // Another try works, and the reason goes.
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_ERROR__", 0);
  });
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("Ready to play: level");
  await expect(inspector(page).getByText(reason)).toHaveCount(0);
});

test("f_324_there_is_no_button_that_must_fail", async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(
      window,
      "__SONARITHM_MOCK_SLOW_ROWS__",
      "The rows are too far apart for audification: 30 days on average. Play the data as notes instead.",
    );
  });
  await open(page, "C:/data/temps.csv");
  await section(page).focus();
  await page.keyboard.press("Enter");
  await expect(inspector(page).getByText(/too far apart/)).toBeVisible();
  await expect(makeButton(page)).toHaveCount(0);
  await expect(applyButton(page)).toHaveCount(0);
  // Nor with a k that nobody could hear.
  const k = inspector(page).getByRole("textbox", { name: "Speed-up k" });
  await k.fill("0.001");
  await k.press("Enter");
  await expect(
    inspector(page).getByText(
      "This speed-up will not compile, so it cannot be applied.",
    ),
  ).toBeVisible();
  await expect(makeButton(page)).toHaveCount(0);
});

test("f_291_apply_k_is_heard_at_once_and_says_so_only_then", async ({
  page,
}) => {
  await open(page, "C:/data/hours.csv");
  await section(page).focus();
  await page.keyboard.press("Enter");
  await tabTo(page, MAKE);
  await page.keyboard.press("Enter");
  await expect(play(page)).toBeFocused();
  /** The length of the sound that Play plays, as the host has it. */
  const loaded = () =>
    page.evaluate(
      () =>
        (Reflect.get(window, "__SONARITHM_MOCK__") as Mock).transport()
          .durationS,
    );
  expect(await loaded()).toBeCloseTo(10.959, 6);
  const k = inspector(page).getByRole("textbox", { name: "Speed-up k" });
  await k.fill("7200000");
  await k.press("Enter");
  await expect(polite(page)).toContainText("k 7,200,000: 43.836 s");
  await applyButton(page).focus();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "Track audification now plays at speed-up k 7,200,000.",
  );
  await expect(polite(page)).not.toContainText("Playback paused");
  // The sound is the new one, not only the spec: before, it had the old length.
  expect(await loaded()).toBeCloseTo(43.836, 6);
  // The button stays, with the focus.
  await expect(applyButton(page)).toBeFocused();
  // While it plays, the new sound pauses it, and that is said with it.
  await page.keyboard.press(`${await primary(page)}+Shift+Space`);
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "Track audification now plays at speed-up k 7,200,000. Playback paused to use the change.",
  );
  // When the spec does not compile, nothing is said to play.
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_ERROR__", 1);
  });
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "The speed-up of track audification is set to k 7,200,000. No sound could be made with it. The log scale has a value that is not above zero.",
  );
});

test("f_324_while_a_live_stream_is_heard_the_button_says_that_it_ends_it", async ({
  page,
}) => {
  await open(page, "C:/data/hours.csv");
  await startListening(page);
  await section(page).focus();
  await page.keyboard.press("Enter");
  await expect(makeButton(page)).toHaveAccessibleDescription(
    `${DOES} ${REPLACES} You will stop hearing the live stream. This also changes the mode from Monitoring to Analysis.`,
  );
});

const HINT = "How many times faster than the data's own rate the series plays.";
const TYPED = `${HINT} You set this one, for this data only. Empty the field to use the app's own.`;

test("f_326_a_typed_speed_up_belongs_to_the_data_that_it_was_typed_for", async ({
  page,
}) => {
  await open(page, "C:/data/hours.csv");
  await section(page).focus();
  await page.keyboard.press("Enter");
  const k = inspector(page).getByRole("textbox", { name: "Speed-up k" });
  const lasts = inspector(page).getByRole("definition").first();
  await expect(k).toHaveValue("28,800,000");
  await expect(k).toHaveAccessibleDescription(HINT);
  await k.fill("7200000");
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("k 7,200,000: 43.836 s");
  await expect(lasts).toHaveText("43.836 s");
  // It is known to whoever is in the field; a changed description could be read out again.
  await expect(k).toBeFocused();
  await expect(k).toHaveAccessibleDescription(HINT);

  // Another file starts with its own, and nothing is said of the first one's.
  await openAnother(page, "C:/data/temps.csv");
  await expect(k).toHaveValue("400");
  await expect(k).toHaveAccessibleDescription(HINT);
  await expect(lasts).toHaveText(/^0\.025 s/);
  await expect(log(page).getByText(/^k /)).toHaveCount(1);
  await expect(makeButton(page)).toHaveAccessibleDescription(
    "Plays y as one sound at speed-up k 400.",
  );
  // What is made is the one that is shown.
  await tabTo(page, MAKE);
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "Ready to play: y as an audification, 0.025 seconds.",
  );
  expect(JSON.parse((await specText(page)) ?? "null")).toMatchObject({
    tracks: [{ mark: "audify", audify: { k: 400 } }],
  });

  // Back at the first file, its k is there again, and the field says that it was typed.
  await page.getByRole("button", { name: "Show hours.csv" }).press("Enter");
  await expect(k).toHaveValue("7,200,000");
  await expect(lasts).toHaveText("43.836 s");
  await expect(k).toHaveAccessibleDescription(TYPED);
  expect(await seriousViolations(page)).toEqual([]);
  // The empty field goes back to the app's own.
  await k.fill("");
  await k.press("Enter");
  await expect(k).toHaveValue("28,800,000");
  await section(page).focus();
  await expect(k).toHaveAccessibleDescription(HINT);
});

test("f_327_another_files_audification_stands_at_its_beginning", async ({
  page,
}) => {
  const transport = () =>
    page.evaluate(() =>
      (Reflect.get(window, "__SONARITHM_MOCK__") as Mock).transport(),
    );
  const forward = page
    .getByRole("toolbar", { name: "Transport" })
    .getByRole("button", { name: "Forward 5 seconds" });
  await open(page, "C:/data/hours.csv");
  await section(page).focus();
  await page.keyboard.press("Enter");
  await makeButton(page).press("Enter");
  await expect(play(page)).toBeFocused();
  await forward.press("Enter");
  await expect(polite(page)).toContainText("At 5 seconds");

  // An edit on the same data keeps the place.
  const k = inspector(page).getByRole("textbox", { name: "Speed-up k" });
  await k.fill("7200000");
  await k.press("Enter");
  await expect(polite(page)).toContainText("k 7,200,000: 43.836 s");
  await applyButton(page).press("Enter");
  await expect(polite(page)).toContainText("now plays at speed-up k 7,200,000");
  expect(await transport()).toMatchObject({ positionS: 5, status: "paused" });
  const loop = page
    .getByRole("toolbar", { name: "Transport" })
    .getByRole("button", { name: "Loop" });
  await loop.press("Enter");
  await expect(loop).toHaveAttribute("aria-pressed", "true");
  // The loop of the whole sound is still one of the whole sound when that lasts longer.
  await k.fill("3600000");
  await k.press("Enter");
  await expect(polite(page)).toContainText("k 3,600,000: 87.672 s");
  await applyButton(page).press("Enter");
  await expect(polite(page)).toContainText("now plays at speed-up k 3,600,000");
  const { durationS } = await transport();
  expect(durationS).toBeCloseTo(87.672, 6);
  expect(await transport()).toMatchObject({
    positionS: 5,
    loopRange: { startS: 0, endS: durationS },
  });

  // Another file's sound starts at 0, without the loop of the first.
  await section(page).focus();
  await openAnother(page, "C:/data/other/hours.csv");
  await makeButton(page).press("Enter");
  await expect(polite(page)).toContainText(
    "Ready to play: level as an audification, 11 seconds. The old spec was replaced",
  );
  expect(await transport()).toMatchObject({
    positionS: 0,
    status: "stopped",
    loopRange: null,
  });
  await expect(loop).toHaveAttribute("aria-pressed", "false");
  await forward.press("Enter");
  await expect(polite(page)).toContainText("At 5 seconds");
});

test("f_329_after_an_audification_play_has_the_focus_also_when_loop_was_used", async ({
  page,
}) => {
  await open(page, "C:/data/hours.csv");
  await section(page).focus();
  await page.keyboard.press("Enter");
  await tabTo(page, MAKE);
  await page.keyboard.press("Enter");
  await expect(play(page)).toBeFocused();
  // Loop is the last button of the toolbar that is used before the focus leaves it.
  const loop = page
    .getByRole("toolbar", { name: "Transport" })
    .getByRole("button", { name: "Loop" });
  await loop.focus();
  await page.keyboard.press("Enter");
  await openAnother(page, "C:/data/other/hours.csv");
  await expect(loop).toBeFocused();
  await toInspector(page);
  await tabTo(page, MAKE);
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("The old spec was replaced");
  await expect(play(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Pause" })).toBeFocused();
});

test("f_329_the_focus_goes_on_when_the_button_of_the_calculator_goes_away", async ({
  page,
}) => {
  await open(page, "C:/data/hours.csv");
  await section(page).focus();
  await page.keyboard.press("Enter");
  await tabTo(page, MAKE);
  // Another file has a button of its own.
  await openFromHere(page, "C:/data/temps.csv");
  await expect(makeButton(page)).toHaveAccessibleDescription(
    "Plays y as one sound at speed-up k 400.",
  );
  await expect(makeButton(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(play(page)).toBeFocused();

  // Undo takes the audification away, and with it the button that applies k to it.
  await applyButton(page).focus();
  await run(page, "Undo");
  await expect(applyButton(page)).toHaveCount(0);
  await expect(makeButton(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(play(page)).toBeFocused();

  // So does another file.
  await applyButton(page).focus();
  await openFromHere(page, "C:/data/hours.csv");
  await expect(applyButton(page)).toHaveCount(0);
  await expect(makeButton(page)).toBeFocused();

  // Data that cannot be audified has no button: the heading is next.
  await page.evaluate(() => {
    Reflect.set(
      window,
      "__SONARITHM_MOCK_SLOW_ROWS__",
      "The rows are too far apart for audification: 30 days on average.",
    );
  });
  await openFromHere(page, "C:/data/months.csv");
  await expect(inspector(page).getByText(/too far apart/)).toBeVisible();
  await expect(makeButton(page)).toHaveCount(0);
  await expect(section(page)).toBeFocused();
});

test("f_329_a_focus_that_is_elsewhere_is_left_alone", async ({ page }) => {
  await open(page, "C:/data/hours.csv");
  await section(page).focus();
  await page.keyboard.press("Enter");
  await tabTo(page, MAKE);
  await openFromHere(page, "C:/data/temps.csv");
  await expect(makeButton(page)).toBeFocused();
  // Close, in the Project region, has its own place for the focus.
  await page
    .getByRole("button", { name: "Close temps.csv", exact: true })
    .press("Enter");
  await expect(
    page.getByRole("button", { name: "Show hours.csv", exact: true }),
  ).toBeFocused();
});
