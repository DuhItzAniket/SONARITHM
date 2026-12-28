// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// Functions in the desktop app (C03-T08b; ADR-0017 "Functions"): the New function dialog
// with live expression checks, the critical-point list on Rust's one cursor (A11Y-10,
// A11Y-24) and the audification calculator, whose all-inaudible readout is "will not
// compile" (SDR-31). Keyboard only; axe on every state.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

interface Mock {
  commands(): string[];
  cursorSets(): string[];
  moveCursor(row: number, origin: string, dataset: string): void;
}

const host = (page: Page) =>
  page.evaluateHandle(() => Reflect.get(window, "__SONARITHM_MOCK__") as Mock);

const dialog = (page: Page) =>
  page.getByRole("dialog", { name: "New function" });

const expression = (page: Page) =>
  dialog(page).getByRole("textbox", { name: "Expression in x" });

const points = (page: Page) =>
  page.getByRole("grid", { name: "Critical points" });

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

/** Runs "New function…" from the command palette, keyboard only. */
async function newFunction(page: Page): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await expect(palette).toBeVisible();
  await page.keyboard.type("New function");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toBeVisible();
  // React Aria moves the focus in after an animation frame (F-176).
  await expect(expression(page)).toBeFocused();
}

/** Opens `x^3 - 3*x` on [-2, 2] through the dialog. */
async function openCubic(page: Page): Promise<void> {
  await newFunction(page);
  await page.keyboard.type("x^3 - 3*x");
  await expect(expression(page)).toHaveAccessibleDescription(
    "Reads as: x^3 - 3*x",
  );
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 50 });
  });
  await page.goto("/e2e.html");
  await expect(page.getByRole("tab", { name: "Plot" })).toBeVisible();
});

test("c03_t08b_the_expression_is_checked_after_a_pause_and_marks_where_it_stops", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("x^2 +");
  // The mark appears after the pause, as text linked to the field; it is not a live
  // region, so typing is never interrupted (keyboard §9).
  await expect(expression(page)).toHaveAttribute("aria-invalid", "true");
  await expect(expression(page)).toHaveAccessibleDescription(
    /The expression does not read here \(at character 6\)\./,
  );
  // The place is said once: the app core's message carries it (#498 review).
  await expect(expression(page)).not.toHaveAccessibleDescription(
    /at character.*at character/,
  );
  await expect(dialog(page).getByRole("alert")).toHaveCount(0);
  expect(await seriousViolations(page)).toEqual([]);
  // Enter with the mark says it and opens nothing.
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toBeVisible();
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(/The expression does not read here \(at character 6\)\.$/);
  expect(
    (await (await host(page)).evaluate((mock) => mock.commands())).filter(
      (command) => command === "function_open",
    ),
  ).toEqual([]);
  await page.keyboard.type(" 1");
  await expect(expression(page)).not.toHaveAttribute("aria-invalid", "true");
  await expect(expression(page)).toHaveAccessibleDescription(
    "Reads as: x^2 + 1",
  );
});

/** What a screen reader reads again by itself when it changes on the focused field (F-238). */
const readAgain = (control: Locator) =>
  control.evaluate((field) => ({
    invalid: field.getAttribute("aria-invalid"),
    description: (field.getAttribute("aria-describedby") ?? "")
      .split(" ")
      .map((id) => document.getElementById(id)?.textContent ?? "")
      .join(" ")
      .trim(),
  }));

test("b03_t09_with_speech_off_typing_an_expression_changes_nothing_a_screen_reader_reads", async ({
  page,
}) => {
  await page.getByRole("application", { name: /^Chart explorer/ }).focus();
  await page.keyboard.press("t");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText("Speech off");
  await newFunction(page);
  const read = () => readAgain(expression(page));
  const before = await read();
  expect(before.description).not.toBe("");
  await page.keyboard.type("x^2 +");
  // The check is on the page, beside the field, as before.
  await expect(dialog(page)).toContainText(
    "The expression does not read here (at character 6).",
  );
  expect(await read()).toEqual(before);
  // Open refuses it, and that is said.
  await page.keyboard.press("Enter");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(/The expression does not read here \(at character 6\)\.$/);
  // The focused field stays as it is, or the reason would come twice (F-294). It is marked
  // and described for someone who comes back to it.
  expect(await read()).toEqual(before);
  await page.keyboard.press("Tab");
  await expect(expression(page)).toHaveAttribute("aria-invalid", "true");
  await expect(expression(page)).toHaveAccessibleDescription(
    /The expression does not read here \(at character 6\)\./,
  );
  await page.keyboard.press("Shift+Tab");
  await expect(expression(page)).toBeFocused();
  await page.keyboard.press("End");
  await page.keyboard.type(" 1");
  await expect(dialog(page)).toContainText("Reads as: x^2 + 1");
  expect(await read()).toEqual(before);
});

test("f_294_a_reason_is_there_after_the_dialog_was_closed_on_it", async ({
  page,
}) => {
  await page.getByRole("application", { name: /^Chart explorer/ }).focus();
  await page.keyboard.press("t");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText("Speech off");
  await newFunction(page);
  await page.keyboard.type("x^2 +");
  await expect(dialog(page)).toContainText("The expression does not read here");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await newFunction(page);
  await expect(expression(page)).toHaveAttribute("aria-invalid", "true");
  await expect(expression(page)).toHaveAccessibleDescription(
    /The expression does not read here/,
  );
});

test("f_294_enter_before_the_check_says_the_reason_by_one_route", async ({
  page,
}) => {
  await newFunction(page);
  const before = await readAgain(expression(page));
  // At once: the check of what was typed waits for a pause.
  await page.keyboard.type("x^2 +");
  await page.keyboard.press("Enter");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(/The expression does not read here \(at character 6\)\.$/);
  await expect(dialog(page)).toContainText("The expression does not read here");
  await expect(dialog(page).getByRole("alert")).toHaveCount(0);
  expect(await readAgain(expression(page))).toEqual(before);
  await page.keyboard.press("Tab");
  await expect(expression(page)).toHaveAccessibleDescription(
    /The expression does not read here/,
  );
});

/** Holds back every `command` from now on, or answers those held and later ones. */
const answers = (
  page: Page,
  method: "hold" | "release",
  command: "function_check" | "function_open",
) =>
  page.evaluate(
    ([name, held]) => {
      const mock = Reflect.get(window, "__SONARITHM_MOCK__") as Record<
        "hold" | "release",
        (command: string) => void
      >;
      mock[name](held);
    },
    [method, command] as const,
  );
const waiting = (page: Page, command: string) =>
  page.evaluate(
    (name) =>
      (
        Reflect.get(window, "__SONARITHM_MOCK__") as {
          waiting(command: string): number;
        }
      ).waiting(name),
    command,
  );
const sent = async (page: Page, command: string) =>
  (await (await host(page)).evaluate((mock) => mock.commands())).filter(
    (name) => name === command,
  ).length;

test("open_waiting_for_the_check_opens_nothing_once_the_dialog_is_closed_or_the_text_changed", async ({
  page,
}) => {
  await newFunction(page);
  await answers(page, "hold", "function_check");
  await page.keyboard.type("x^2");
  await page.keyboard.press("Enter");
  await expect.poll(() => waiting(page, "function_check")).toBeGreaterThan(0);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await answers(page, "release", "function_check");
  await newFunction(page);
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x^2");

  await answers(page, "hold", "function_check");
  await page.keyboard.press("End");
  await page.keyboard.type(" + 1");
  await page.keyboard.press("Enter");
  await page.keyboard.type("0");
  await answers(page, "release", "function_check");
  await expect(expression(page)).toHaveAccessibleDescription(
    "Reads as: x^2 + 10",
  );
  await expect(dialog(page)).toBeVisible();
  expect(await sent(page, "function_open")).toBe(0);
});

test("open_pressed_again_while_it_is_under_way_opens_one_function", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("x^2");
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x^2");
  await answers(page, "hold", "function_open");
  await page.keyboard.press("Enter");
  await expect.poll(() => waiting(page, "function_open")).toBe(1);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  expect(await waiting(page, "function_open")).toBe(1);
  // Closed meanwhile, it is still opened, and leaves a dialog opened since alone.
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await newFunction(page);
  await answers(page, "release", "function_open");
  await expect(
    page.locator('[role="log"]').getByText("x^2").first(),
  ).toBeAttached();
  await expect(dialog(page)).toBeVisible();
  expect(await sent(page, "function_open")).toBe(1);
});

/** Makes the next `command` fail. */
const failNext = (page: Page, command: string) =>
  page.evaluate((name) => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        fail(command: string): void;
      }
    ).fail(name);
  }, command);

/** Everything said so far, oldest first. */
const saidSoFar = (page: Page) =>
  page.locator('[role="log"]').first().textContent();
const COMPUTING = "Computing the function…";

test("a_function_that_takes_long_is_said_to_be_computed_once_and_shown", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("x^2");
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x^2");
  await answers(page, "hold", "function_open");
  await page.keyboard.press("Enter");
  await expect.poll(() => waiting(page, "function_open")).toBe(1);
  // Nothing yet: most functions open before there is anything to say.
  await expect(dialog(page)).not.toContainText(COMPUTING);
  await expect(dialog(page)).toContainText(COMPUTING);
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(COMPUTING);
  // The announcer says it: nothing in the dialog is a live region or describes the field.
  await expect(dialog(page).locator("[aria-live], [role=alert]")).toHaveCount(
    0,
  );
  await expect(expression(page)).toBeFocused();
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x^2");
  expect(await seriousViolations(page)).toEqual([]);
  // Pressed again and waited on, it is not said again.
  await page.keyboard.press("Enter");
  await page.waitForTimeout(1500);
  await answers(page, "release", "function_open");
  await expect(dialog(page)).toHaveCount(0);
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(/^2 zeros, /);
  expect((await saidSoFar(page))?.split(COMPUTING)).toHaveLength(2);
  // The next one starts without it.
  await newFunction(page);
  await expect(dialog(page)).not.toContainText(COMPUTING);
});

test("a_function_that_opens_at_once_says_nothing_of_the_wait", async ({
  page,
}) => {
  await openCubic(page);
  await page.waitForTimeout(1500);
  const said = await saidSoFar(page);
  expect(said).toContain("2 zeros, ");
  expect(said).not.toContain(COMPUTING);
});

test("a_function_still_computed_after_its_dialog_was_closed_says_so_too", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("x^2");
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x^2");
  await answers(page, "hold", "function_open");
  await page.keyboard.press("Enter");
  await expect.poll(() => waiting(page, "function_open")).toBe(1);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(COMPUTING);
  // A dialog opened since is not the one that waits.
  await newFunction(page);
  await expect(dialog(page)).not.toContainText(COMPUTING);
  await answers(page, "release", "function_open");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(/^2 zeros, /);
  await expect(dialog(page)).toBeVisible();
});

test("a_check_that_waits_for_the_app_core_is_a_wait_too", async ({ page }) => {
  await newFunction(page);
  await answers(page, "hold", "function_check");
  await page.keyboard.type("x^2");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toContainText(COMPUTING);
  // Typing on stops this Open: it is no longer waited for.
  await page.keyboard.type(" + 1");
  await answers(page, "release", "function_check");
  await expect(dialog(page)).not.toContainText(COMPUTING);
  await expect(dialog(page)).toBeVisible();
  expect(await sent(page, "function_open")).toBe(0);
});

test("a_function_refused_after_a_long_wait_shows_only_the_reason", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("x^2");
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x^2");
  await answers(page, "hold", "function_open");
  await failNext(page, "function_open");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toContainText(COMPUTING);
  await answers(page, "release", "function_open");
  await expect(dialog(page).getByRole("alert")).toBeVisible();
  await expect(dialog(page)).not.toContainText(COMPUTING);
  // Tried again, the old reason is gone while it computes, and the same one comes anew.
  await answers(page, "hold", "function_open");
  await failNext(page, "function_open");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toContainText(COMPUTING);
  await expect(dialog(page).getByRole("alert")).toHaveCount(0);
  await answers(page, "release", "function_open");
  await expect(dialog(page).getByRole("alert")).toBeVisible();
  // With the dialog closed there is no place for the reason, so it is said.
  await answers(page, "hold", "function_open");
  await failNext(page, "function_open");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  // The region still has the first one's text, so the log tells when it was said again.
  await expect
    .poll(async () => (await saidSoFar(page))?.split(COMPUTING).length)
    .toBe(4);
  await answers(page, "release", "function_open");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(/The request failed/);
});

test("f_294_with_two_numbers_missing_the_focused_one_keeps_its_own_reason", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("x^2");
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x^2");
  for (const name of ["From x", "To x"]) {
    await dialog(page).getByRole("textbox", { name }).focus();
    await page.keyboard.press("ControlOrMeta+a");
    await page.keyboard.press("Backspace");
  }
  await page.keyboard.press("Enter");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText("Enter a number for From x.");
  await expect(
    dialog(page).getByRole("textbox", { name: "To x" }),
  ).toHaveAccessibleDescription(/Enter a number for To x\./);
});

test("c03_t08b_an_error_with_no_place_names_no_character", async ({ page }) => {
  await newFunction(page);
  // The mock host answers `@` with a refusal that has no span (a variable count).
  await page.keyboard.type("x @ 2");
  await expect(expression(page)).toHaveAttribute("aria-invalid", "true");
  await expect(expression(page)).toHaveAccessibleDescription(
    /The expression cannot be used: Too many variables\./,
  );
  await expect(expression(page)).not.toHaveAccessibleDescription(
    /at character/,
  );
  // And `#` with no diagnostic at all: a plain sentence, no stray position.
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("x #");
  await expect(expression(page)).toHaveAccessibleDescription(
    /The expression does not read\./,
  );
  await expect(expression(page)).not.toHaveAccessibleDescription(
    /at character/,
  );
});

test("c03_t08b_an_empty_number_field_is_refused_in_words", async ({ page }) => {
  await newFunction(page);
  await page.keyboard.type("x^2");
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x^2");
  const from = dialog(page).getByRole("textbox", { name: "From x" });
  await from.focus();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.press("Backspace");
  const before = await readAgain(from);
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toBeVisible();
  // Said once: beside the field while it has the focus, its description after that (F-294).
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText("Enter a number for From x.");
  await expect(dialog(page)).toContainText("Enter a number for From x.");
  expect(await readAgain(from)).toEqual(before);
  await expression(page).focus();
  await expect(from).toHaveAttribute("aria-invalid", "true");
  await expect(from).toHaveAccessibleDescription(/Enter a number for From x\./);
  await from.focus();
  expect(
    (await (await host(page)).evaluate((mock) => mock.commands())).filter(
      (command) => command === "function_open",
    ),
  ).toEqual([]);
  // A number clears the error once the field commits it (on leaving it, as React Aria's
  // NumberField does).
  await page.keyboard.type("-3");
  await page.keyboard.press("Tab");
  await expect(from).not.toHaveAttribute("aria-invalid", "true");
});

test("c03_t08b_every_control_has_a_name_and_the_dialog_returns_the_focus", async ({
  page,
}) => {
  await newFunction(page);
  for (const name of ["From x", "To x", "Samples"]) {
    await expect(dialog(page).getByRole("textbox", { name })).toBeVisible();
  }
  await expect(
    dialog(page).getByRole("textbox", { name: "From x" }),
  ).toHaveAccessibleDescription("The x range the function is sampled over.");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
});

test("a11y_24_opening_a_function_lists_its_critical_points", async ({
  page,
}) => {
  await openCubic(page);
  // The function becomes the shown dataset; the Inspector lists its points as text.
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  await expect(
    inspector.getByText(/^f\(x\) = x\^3 - 3\*x from x = -10 to 10/),
  ).toBeVisible();
  // Opening says what was found, then the function, politely.
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(
    /^2 zeros, 1 local maximum and 1 horizontal asymptote\. f\(x\) = x\^3 - 3\*x from x = -10 to 10/,
  );
  await expect(points(page).getByRole("row")).toHaveText([
    "zero at x = -1",
    "local maximum at x = 0, y = 1",
    "zero at x = 1",
    "horizontal asymptote y = 0",
  ]);
  expect(await seriousViolations(page)).toEqual([]);
});

test("a11y_10_enter_on_a_point_moves_the_one_cursor_and_the_list_marks_it", async ({
  page,
}) => {
  await openCubic(page);
  const rows = points(page).getByRole("row");
  await rows.first().focus();
  await page.keyboard.press("ArrowDown");
  await expect(rows.nth(1)).toBeFocused();
  // Moving through the list sends nothing and marks nothing.
  expect(
    await (await host(page)).evaluate((mock) => mock.cursorSets()),
  ).toEqual([]);
  await expect(points(page).locator('[aria-current="true"]')).toHaveCount(0);
  await page.keyboard.press("Enter");
  await expect
    .poll(async () => (await host(page)).evaluate((mock) => mock.cursorSets()))
    .toEqual([JSON.stringify({ dataset: "f1", row: 20, origin: "nav" })]);
  await expect(rows.nth(1)).toHaveAttribute("aria-current", "true");
  // The cursor moved by another view: the mark follows, the focus stays.
  await (
    await host(page)
  ).evaluate((mock) => {
    mock.moveCursor(30, "plot", "f1");
  });
  await expect(rows.nth(2)).toHaveAttribute("aria-current", "true");
  await expect(rows.nth(1)).not.toHaveAttribute("aria-current");
  await expect(rows.nth(1)).toBeFocused();
  // A feature without a row says so and moves nothing.
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText("horizontal asymptote y = 0 has no row to go to.");
  expect(
    await (await host(page)).evaluate((mock) => mock.cursorSets()),
  ).toHaveLength(1);
});

test("t_18_find_a_functions_zeros_and_extrema_with_n_and_shift_n", async ({
  page,
}) => {
  // T-18 by keyboard alone: open a function, choose what to hear, go to the explorer, and N
  // walks its critical points in x order, each said; the list marks the one under the cursor
  // (A11Y-10).
  await openCubic(page);
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type("Choose what to hear");
  await page.keyboard.press("Enter");
  const choose = page.getByRole("dialog", { name: "Choose what to hear" });
  await expect(
    choose.getByRole("button", { name: "Make the sound" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(choose).toHaveCount(0);
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText("Ready to play: y, 12.5 seconds.");
  const explorer = page.getByRole("application", {
    name: "Chart explorer, f(x) = x^3 - 3*x",
  });
  await explorer.focus();
  const polite = page.locator('[data-announcer] [aria-live="polite"]');
  const rows = points(page).getByRole("row");
  await page.keyboard.press("n");
  await expect(polite).toHaveText("zero at x = -1");
  await expect(rows.nth(0)).toHaveAttribute("aria-current", "true");
  await page.keyboard.press("n");
  await expect(polite).toHaveText("local maximum at x = 0, y = 1");
  await page.keyboard.press("n");
  await expect(polite).toHaveText("zero at x = 1");
  await expect(rows.nth(2)).toHaveAttribute("aria-current", "true");
  // Past the last one it stays put.
  await page.keyboard.press("n");
  await expect(rows.nth(2)).toHaveAttribute("aria-current", "true");
  // Shift+N goes back.
  await page.keyboard.press("Shift+N");
  await expect(polite).toHaveText("local maximum at x = 0, y = 1");
  await expect(rows.nth(1)).toHaveAttribute("aria-current", "true");
  // The explorer kept the focus throughout.
  await expect(explorer).toBeFocused();
  expect(await seriousViolations(page)).toEqual([]);
});

test("c03_t08c_k_applies_to_the_audification_track_as_one_edit", async ({
  page,
}) => {
  await openCubic(page);
  await page.getByRole("button", { name: "Audification calculator" }).click();
  // No spec yet: there is nothing to apply k to, but an audification can be made.
  await expect(
    page.getByRole("button", { name: "Make an audification" }),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: /^Apply k to/ })).toHaveCount(
    0,
  );
  // A session whose spec audifies this function (f1, the first function opened).
  await page.addInitScript(() => {
    Reflect.set(
      window,
      "__SONARITHM_MOCK_SPEC__",
      JSON.stringify({
        specVersion: "0.4",
        data: { source: { kind: "dataset", id: "f1" } },
        tracks: [{ id: "a", mark: "audify" }],
      }),
    );
  });
  await page.goto("/e2e.html");
  await expect(page.getByRole("tab", { name: "Plot" })).toBeVisible();
  await openCubic(page);
  await page.getByRole("button", { name: "Audification calculator" }).click();
  await expect(
    page.getByRole("button", { name: "Apply k to track a" }),
  ).toBeEnabled();
  await page
    .getByRole("button", { name: "Use the seismic speed-up (k = 2200)" })
    .focus();
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: "Apply k to track a" }).focus();
  await page.keyboard.press("Enter");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toContainText("Track a now plays at speed-up k 2,200.");
  const applied = await page.evaluate(() => {
    const mock = Reflect.get(window, "__SONARITHM_MOCK__") as {
      specText(): string | null;
    };
    return JSON.parse(mock.specText() ?? "null") as {
      tracks: { audify?: { k: number } }[];
    };
  });
  expect(applied.tracks[0]?.audify?.k).toBe(2200);
  expect(await seriousViolations(page)).toEqual([]);
});

test("sdr_31_the_calculator_reads_out_and_an_inaudible_band_will_not_compile", async ({
  page,
}) => {
  await openCubic(page);
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  await inspector
    .getByRole("button", { name: "Audification calculator" })
    .press("Enter");
  const readout = inspector.getByRole("definition");
  // 0.025 s: the note about a click stands beside it (RFC-0007 amendment 4).
  await expect(readout).toHaveText([
    "0.025 s Very short: it may be heard as a click.",
    "40 to 20,000 Hz",
    "40 to 20,000 Hz",
  ]);
  const k = inspector.getByRole("textbox", { name: "Speed-up k" });
  await expect(k).toHaveValue("400");
  // The seismic preset: part of the band is above hearing.
  await inspector
    .getByRole("button", { name: "Use the seismic speed-up (k = 2200)" })
    .press("Enter");
  await expect(k).toHaveValue("2,200");
  // The committed k is summarised once, politely (#498 review). What was said just before
  // may still be in the same announcement (F-233).
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(
    /(^|\. )k 2,200: [\d.,]+ s, [\d.,]+ to [\d.,]+ Hz, audible [\d.,]+ to [\d.,]+ Hz\. Very short: it may be heard as a click\.$/,
  );
  await expect(
    inspector.getByText(/^Part of the band is outside 20 Hz to 20 kHz/),
  ).toBeVisible();
  // A longer sound has no such note, and the summary of its k does not say it.
  await k.fill("40");
  await k.press("Enter");
  await expect(
    page.locator('[data-announcer] [aria-live="polite"]'),
  ).toHaveText(/k 40: 0\.25 s, [^k]* audible 20 to 2,000 Hz$/);
  await expect(readout.nth(0)).toHaveText("0.25 s");
  // A tiny k puts the whole band below hearing: an error, never a normal readout.
  await k.fill("0.001");
  await k.press("Enter");
  await expect(
    inspector.getByText(/^Will not compile: the whole band is outside/),
  ).toBeVisible();
  await expect(readout.nth(2)).toHaveText("None");
  // Small band edges keep their digits (0.0001 Hz to 0.05 Hz, not 0 to 0.1).
  await expect(readout.nth(1)).toHaveText("0.0001 to 0.05 Hz");
  expect(await seriousViolations(page)).toEqual([]);
});

test("f_258_rows_too_far_apart_are_a_note_and_said_only_after_an_entry", async ({
  page,
}) => {
  const reason =
    "The rows are too far apart for audification: 1 hour on average. Play the data as notes instead.";
  await page.addInitScript((text) => {
    Reflect.set(window, "__SONARITHM_MOCK_SLOW_ROWS__", text);
  }, reason);
  await page.goto("/e2e.html");
  await expect(page.getByRole("tab", { name: "Plot" })).toBeVisible();
  await openCubic(page);
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  await inspector
    .getByRole("button", { name: "Audification calculator" })
    .press("Enter");
  // The reason stands alone: no "cannot read this dataset", no k that nobody entered.
  await expect(inspector.getByText(reason, { exact: true })).toBeVisible();
  await expect(inspector.getByText(/cannot read this dataset/)).toHaveCount(0);
  const k = inspector.getByRole("textbox", { name: "Speed-up k" });
  await expect(k).toHaveValue("");
  // Opening the calculator says nothing by itself, like the first readout.
  const polite = page.locator('[data-announcer] [aria-live="polite"]');
  await expect(polite).not.toContainText("too far apart");
  expect(await seriousViolations(page)).toEqual([]);
  // A k of the listener's own is read out as always; emptying the field says the reason.
  await k.fill("400");
  await k.press("Enter");
  await expect(polite).toContainText("k 400:");
  await expect(inspector.getByText(reason, { exact: true })).toHaveCount(0);
  await k.fill("");
  await k.press("Enter");
  await expect(inspector.getByText(reason, { exact: true })).toBeVisible();
  await expect(polite).toContainText(reason);
  await expect(
    page.locator('[data-announcer] [aria-live="assertive"]'),
  ).toHaveText("");
});

test("c03_t08b_a_second_function_shows_its_own_critical_points", async ({
  page,
}) => {
  // #498 review: the Inspector asks the app core for the function behind the shown
  // dataset by its ID, so a second function replaces the first one's points.
  await openCubic(page);
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  await expect(inspector.getByText(/^f\(x\) = x\^3 - 3\*x from/)).toBeVisible();
  await newFunction(page);
  // The dialog keeps the last expression; select it and type over it.
  await page.keyboard.press("Home");
  await page.keyboard.press("Shift+End");
  await page.keyboard.type("x^2 - 1");
  await expect(expression(page)).toHaveAccessibleDescription(
    "Reads as: x^2 - 1",
  );
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(inspector.getByText(/^f\(x\) = x\^2 - 1 from/)).toBeVisible();
  await expect(inspector.getByText(/^f\(x\) = x\^3 - 3\*x from/)).toHaveCount(
    0,
  );
  expect(
    (await (await host(page)).evaluate((mock) => mock.commands())).filter(
      (command) => command === "function_info",
    ).length,
  ).toBeGreaterThanOrEqual(2);
});

const spokenText = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const number = (page: Page, name: string) =>
  dialog(page).getByRole("textbox", { name, exact: true });
const valueButton = (page: Page, name: string) =>
  dialog(page).getByRole("button", { name: `Set a value for ${name}` });
const opens = async (page: Page) =>
  (await (await host(page)).evaluate((mock) => mock.commands())).filter(
    (command) => command === "function_open",
  ).length;

test("c03_t08_names_in_an_expression_get_values_by_keyboard_alone", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("a*x^2 + b");
  await expect(expression(page)).toHaveAccessibleDescription(
    /a is not known \(at character 1\)\. Check the spelling, or set a value for it with the next button\.$/,
  );
  expect(await seriousViolations(page)).toEqual([]);
  // The next stop is the button, and it hands the focus on to the value, ready to type over.
  await page.keyboard.press("Tab");
  await expect(valueButton(page, "a")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(number(page, "Value of a")).toBeFocused();
  await expect(number(page, "Value of a")).toHaveValue("1");
  await expect(valueButton(page, "a")).toHaveCount(0);
  await page.keyboard.type("0.00025");
  // The expression reads on to the next name.
  await expect(valueButton(page, "b")).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(valueButton(page, "b")).toBeFocused();
  // Every digit is kept.
  await expect(number(page, "Value of a")).toHaveValue("0.00025");
  await page.keyboard.press("Enter");
  await expect(number(page, "Value of b")).toBeFocused();
  await expect(expression(page)).toHaveAccessibleDescription(
    "Reads as: a*x^2 + b",
  );
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.type("-3");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(spokenText(page)).toContainText(
    "f(x) = a*x^2 + b with a = 0.00025, b = -3 from x = -10 to 10, 1000 samples",
  );
});

test("c03_t08_a_mistyped_name_never_becomes_a_number_by_itself", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("pie*x");
  // Enter before the check: it says what is wrong and opens nothing.
  await page.keyboard.press("Enter");
  await expect(spokenText(page)).toContainText(
    "pie is not known (at character 1). Check the spelling, or set a value for it with the next button.",
  );
  await expect(dialog(page)).toBeVisible();
  await expect(number(page, "Value of pie")).toHaveCount(0);
  expect(await opens(page)).toBe(0);
  // An unknown function cannot have a value: the app core's own reason, and no button.
  await expression(page).fill("sn(x)");
  await expect(expression(page)).toHaveAccessibleDescription(
    /`sn` is not a known function/,
  );
  await expect(
    dialog(page).getByRole("button", { name: /^Set a value/ }),
  ).toHaveCount(0);
});

test("c03_t08_a_value_goes_with_its_name_and_an_empty_one_is_asked_for", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("a*x");
  await valueButton(page, "a").press("Enter");
  await page.keyboard.type("7");
  await page.keyboard.press("Shift+Tab");
  await expect(expression(page)).toBeFocused();
  await expression(page).fill("x");
  await expect(number(page, "Value of a")).toHaveCount(0);
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x");
  await expression(page).fill("x + a");
  await expect(number(page, "Value of a")).toHaveValue("7");
  // Emptied, it is named before the range is looked at, and nothing opens.
  await number(page, "Value of a").fill("");
  await number(page, "From x").fill("");
  await expression(page).press("Enter");
  await expect(spokenText(page)).toContainText(
    "Enter a number for Value of a.",
  );
  await expect(number(page, "Value of a")).toHaveAccessibleDescription(
    /Enter a number for Value of a\./,
  );
  expect(await opens(page)).toBe(0);
});

test("c03_t08_the_range_is_divided_by_a_step_instead_of_a_number_of_samples", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("x^2");
  await expect(expression(page)).toHaveAccessibleDescription("Reads as: x^2");
  // Each number keeps the digits that were typed: before, 3.14159 became 3.142.
  await number(page, "From x").fill("0");
  await number(page, "To x").fill("3.14159");
  await number(page, "To x").press("Tab");
  await expect(number(page, "To x")).toHaveValue("3.14159");
  const sampling = dialog(page).getByRole("button", { name: /Sampling$/ });
  await expect(sampling).toBeFocused();
  await expect(sampling).toHaveAccessibleName(/Number of samples/);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(sampling).toBeFocused();
  // It starts near the thousand samples that there would have been.
  await expect(number(page, "Samples")).toHaveCount(0);
  await expect(number(page, "Step in x")).toHaveValue("0.003");
  await expect(number(page, "Step in x")).toHaveAccessibleDescription(
    "The distance from one sample to the next.",
  );
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Tab");
  await expect(number(page, "Step in x")).toBeFocused();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("0.0005");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(spokenText(page)).toContainText(
    "f(x) = x^2 from x = 0 to 3.14159, a step of 0.0005",
  );
});

test("f_351_a_new_function_takes_numbers_with_an_exponent", async ({
  page,
}) => {
  await newFunction(page);
  await page.keyboard.type("a*x");
  await valueButton(page, "a").press("Enter");
  // Typed key by key: the field dropped the letter, so that 1e-5 was read as 15.
  const type = async (name: string, text: string, shown: string) => {
    await number(page, name).focus();
    await number(page, name).selectText();
    await page.keyboard.type(text);
    await page.keyboard.press("Tab");
    await expect(number(page, name)).toHaveValue(shown);
  };
  await type("Value of a", "2.5e-6", "0.0000025");
  await type("From x", "-1e-5", "-0.00001");
  await type("To x", "1e-5", "0.00001");
  await number(page, "To x").press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(spokenText(page)).toContainText(
    "with a = 0.0000025 from x = -0.00001 to 0.00001",
  );
});
