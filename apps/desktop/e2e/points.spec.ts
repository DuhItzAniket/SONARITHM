// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The correction view by keyboard alone (C02-T11; task T-17; ADR-0017 "Chart points and
// edits", keyboard-and-navigation §5.12): find a low-confidence point, hear it, correct it
// and hear it said as edited; the overlay and the table stay on one point; the correction
// file exports and imports.
import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { inView } from "./in-view.ts";
import { startListening, stopListening } from "./live.ts";
import { seeSystem } from "./platform.ts";

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');

/**
 * Keeps every text the live regions are given, from the start of each page. A region's present
 * text is only the last one: another announcement can follow by itself, as after a correction
 * that is compiled, and a slow browser then looks too late.
 */
const keepWhatIsHeard = (page: Page) =>
  page.addInitScript(() => {
    const heard: { texts: string[]; from: number } = { texts: [], from: 0 };
    Reflect.set(window, "__HEARD__", heard);
    new MutationObserver((changes) => {
      const regions = new Set(
        changes.flatMap(({ target }) => {
          const at = target instanceof Element ? target : target.parentElement;
          const region = at?.closest("[data-announcer] [aria-live]");
          return region === null || region === undefined ? [] : [region];
        }),
      );
      for (const region of regions) {
        const text = region.textContent;
        if (text !== "") heard.texts.push(text);
      }
    }).observe(document, {
      childList: true,
      characterData: true,
      subtree: true,
    });
  });

const heardSoFar = (page: Page) =>
  page.evaluate(
    () => (Reflect.get(window, "__HEARD__") as { texts: string[] }).texts,
  );

/** From here on, {@link hears} counts only what is announced later. */
const listenFromNow = (page: Page) =>
  page.evaluate(() => {
    const heard = Reflect.get(window, "__HEARD__") as {
      texts: string[];
      from: number;
    };
    heard.from = heard.texts.length;
  });

/** Waits until `text` has been announced: together with, or after, the last one waited for. */
async function hears(page: Page, text: string): Promise<void> {
  await expect
    .poll(
      () =>
        page.evaluate((wanted) => {
          const heard = Reflect.get(window, "__HEARD__") as {
            texts: string[];
            from: number;
          };
          const at = heard.texts.findIndex(
            (each, i) => i >= heard.from && each.includes(wanted),
          );
          if (at < 0) return heard.texts.slice(heard.from).join(" | ");
          heard.from = at;
          return wanted;
        }, text),
      `announced: ${text}`,
    )
    .toBe(text);
}

const commands = (page: Page) =>
  page.evaluate(() =>
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as { commands(): string[] }
    ).commands(),
  );

/** Runs a palette command by its name, waiting for the palette as WebKit needs. */
async function run(page: Page, name: string): Promise<void> {
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(name);
  await page.keyboard.press("Enter");
}

/** Types `value` into the field named `name`, over what it holds. */
async function setField(page: Page, name: string, value: string) {
  const field = page
    .getByRole("textbox", { name, exact: true })
    .or(page.getByRole("spinbutton", { name, exact: true }));
  await field.focus();
  await field.selectText();
  await page.keyboard.type(value);
  await page.keyboard.press("Tab");
}

test.beforeEach(async ({ page }) => {
  await keepWhatIsHeard(page);
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 6, chart: true });
  });
  await page.goto("/e2e.html");
  await expect(
    page.getByRole("application", { name: /^Chart explorer/ }),
  ).toBeVisible();
});

test("c02_t11_a_low_confidence_point_is_found_heard_corrected_and_said_as_edited", async ({
  page,
}) => {
  await run(page, "Points");
  const table = page.getByRole("grid", { name: "Points of Readings" });
  await expect(table).toBeVisible();
  await expect(
    page.getByRole("img", { name: "Readings, with 6 points marked" }),
  ).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);

  // Sorting by provenance puts the least certain point first.
  await table.getByRole("columnheader", { name: /^Provenance/ }).focus();
  await page.keyboard.press("Enter");
  await hears(page, "Sorted by Provenance, ascending");
  const first = table.getByRole("row").nth(1);
  await expect(first.getByRole("rowheader")).toHaveText("Series 1#3");
  // Focusing it moves the cursor there, which plays its cue; table and overlay agree.
  await first.getByRole("rowheader").focus();
  await expect.poll(() => commands(page)).toContain("cursor_set");
  await expect(first).toHaveAttribute("aria-selected", "true");
  await expect(
    page.locator('[data-point="Series 1#3"][data-selected]'),
  ).toHaveCount(1);

  // Correct it, and hear it said from the new reading as edited.
  await setField(page, "New value", "50");
  await page.getByRole("button", { name: "Correct value" }).focus();
  await page.keyboard.press("Enter");
  await hears(page, "Series 1#3: 50, edited");
  await expect(
    page.locator('[data-point="Series 1#3"][data-kind="edited"]'),
  ).toHaveCount(1);

  // The next point of lowest confidence, after the cursor.
  await run(page, "Next point of lowest confidence");
  await expect(table.getByRole("row", { name: /Series 1#4/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
});

test("c02_t11_the_correction_file_exports_and_imports_with_a_preview", async ({
  page,
}) => {
  await run(page, "Points");
  await setField(page, "Export to", "C:/charts/rain.corrections.json");
  await page.getByRole("button", { name: "Export" }).focus();
  await page.keyboard.press("Enter");
  await hears(page, "Corrections exported to rain.corrections.json.");
  await setField(page, "Import from", "C:/charts/shared.json");
  await page.getByRole("button", { name: "Preview" }).focus();
  await page.keyboard.press("Enter");
  await hears(
    page,
    "2 edits apply; one conflicts with an edit here; 0 are here already.",
  );
  await page.getByRole("button", { name: "Import", exact: true }).focus();
  await page.keyboard.press("Enter");
  await hears(page, "2 edits imported.");
  expect(await commands(page)).toContain("corrections_import");
});

/** The mock host's test hooks for the correction view. */
interface PointsMock {
  imageSends(): number;
  undoCorrection(): void;
}
const imageSends = (page: Page) =>
  page.evaluate(() =>
    (Reflect.get(window, "__SONARITHM_MOCK__") as PointsMock).imageSends(),
  );
const undoElsewhere = (page: Page) =>
  page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as PointsMock).undoCorrection();
  });

test("c02_t11_after_a_delete_the_next_row_has_the_focus_and_a_second_press_does_nothing", async ({
  page,
}) => {
  await run(page, "Points");
  const table = page.getByRole("grid", { name: "Points of Readings" });
  await table.getByRole("rowheader", { name: "Series 1#2" }).focus();
  const remove = page.getByRole("button", { name: "Delete point" });
  await remove.focus();
  const imagesBefore = await imageSends(page);
  // Two presses at once: the second, while the first is under way, does nothing.
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await hears(page, "Series 1#2 deleted. Series 1#3 selected.");
  await expect(
    table.getByRole("rowheader", { name: "Series 1#3" }),
  ).toBeFocused();
  await expect(table.getByRole("row")).toHaveCount(1 + 5);
  expect(
    (await commands(page)).filter((c) => c === "chart_point_edit"),
  ).toHaveLength(1);
  // The image came with the first load only: reading the points again leaves it out.
  expect(await imageSends(page)).toBe(imagesBefore);

  // The last row's delete gives the focus to the one before it.
  await table.getByRole("rowheader", { name: "Series 1#5" }).focus();
  await remove.focus();
  await page.keyboard.press("Enter");
  await expect(
    table.getByRole("rowheader", { name: "Series 1#4" }),
  ).toBeFocused();
});

test("c02_t11_an_undo_elsewhere_reads_the_points_again_and_a_new_point_gets_a_new_id", async ({
  page,
}) => {
  await run(page, "Points");
  const table = page.getByRole("grid", { name: "Points of Readings" });
  await setField(page, "x", "Jul");
  await setField(page, "Value", "20");
  await page.getByRole("button", { name: "Add point" }).focus();
  await page.keyboard.press("Enter");
  await expect(table.getByRole("rowheader", { name: "+e1" })).toBeVisible();
  // Undone from the history, not from this view: the tab reads its points again.
  await undoElsewhere(page);
  await expect(table.getByRole("rowheader", { name: "+e1" })).toHaveCount(0);
  await setField(page, "x", "Jul");
  await setField(page, "Value", "25");
  await page.getByRole("button", { name: "Add point" }).focus();
  await page.keyboard.press("Enter");
  await expect(table.getByRole("rowheader", { name: "+e2" })).toBeVisible();
  await expect(table.getByRole("rowheader", { name: "+e1" })).toHaveCount(0);
});

test("c02_t11_undo_and_redo_of_a_correction_say_correction_not_spec_change", async ({
  page,
}) => {
  const mod = await primary(page);
  await run(page, "Points");
  const table = page.getByRole("grid", { name: "Points of Readings" });
  const row = table.getByRole("rowheader", { name: "Series 1#3" });
  await row.focus();
  await setField(page, "New value", "50");
  await page.getByRole("button", { name: "Correct value" }).focus();
  await page.keyboard.press("Enter");
  await hears(page, "Series 1#3: 50, edited");

  // Undo from the table (not a text field) goes through the app's one history, which holds
  // corrections and spec edits alike, and says which it undid (#528 review).
  await row.focus();
  await page.keyboard.press(`${mod}+z`);
  await hears(page, "Undid correction: Correct Series 1#3 to 50");
  await expect(
    page.locator('[data-point="Series 1#3"][data-kind="edited"]'),
  ).toHaveCount(0);
  expect(await commands(page)).toContain("history_undo");

  await row.focus();
  await page.keyboard.press(mod === "Meta" ? "Meta+Shift+z" : "Control+y");
  await hears(page, "Redid correction: Correct Series 1#3 to 50");
  await expect(
    page.locator('[data-point="Series 1#3"][data-kind="edited"]'),
  ).toHaveCount(1);
});

test("c02_t11_an_export_over_an_existing_file_asks_first_with_cancel_the_default", async ({
  page,
}) => {
  await run(page, "Points");
  await setField(page, "Export to", "C:/charts/existing.json");
  const exportButton = page.getByRole("button", { name: "Export" });
  await exportButton.focus();
  await page.keyboard.press("Enter");
  const ask = page.getByRole("alertdialog", {
    name: "existing.json already exists. Replace it?",
  });
  await expect(ask).toBeVisible();
  // Cancel is the default: Enter keeps the file, and nothing is exported.
  await expect(ask.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(ask).toHaveCount(0);
  expect((await heardSoFar(page)).join()).not.toContain("Corrections exported");
  // Asked again, Replace writes it.
  await exportButton.focus();
  await page.keyboard.press("Enter");
  await ask.getByRole("button", { name: "Replace" }).focus();
  await page.keyboard.press("Enter");
  await hears(page, "Corrections exported to existing.json.");
});

test("c02_t11_the_points_palette_commands_move_the_focus_into_the_table", async ({
  page,
}) => {
  const table = page.getByRole("grid", { name: "Points of Readings" });
  await run(page, "Points");
  // No point is selected yet: the first row takes the focus, never the page.
  await expect(
    table.getByRole("rowheader", { name: "Series 1#0" }),
  ).toBeFocused();
  await run(page, "Next point of lowest confidence");
  await expect(
    table.getByRole("rowheader", { name: "Series 1#2" }),
  ).toBeFocused();
});

/** The mock host's hooks to hold back its answers, as a busy app core would (F-246). */
interface HoldMock {
  hold(command: string): void;
  release(command: string): void;
  moveCursor(row: number, origin: "plot" | "nav"): unknown;
}
const hold = (page: Page, command: string) =>
  page.evaluate((name) => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as HoldMock).hold(name);
  }, command);
const release = (page: Page, command: string) =>
  page.evaluate((name) => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as HoldMock).release(name);
  }, command);

const points = (page: Page) =>
  page.getByRole("grid", { name: "Points of Readings" });
const header = (page: Page, id: string) =>
  points(page).getByRole("rowheader", { name: id, exact: true });
const form = (page: Page) =>
  page.getByRole("region", { name: "Selected point" });

/** The form, the selected row and the overlay's ring all name point `id`, and no other. */
async function expectChosen(page: Page, id: string): Promise<void> {
  await expect(form(page)).toContainText(`${id}: `);
  await expect(
    points(page).getByRole("row", { selected: true }).getByRole("rowheader"),
  ).toHaveText(id);
  await expect(page.locator("[data-point][data-selected]")).toHaveAttribute(
    "data-point",
    id,
  );
}

/** Opens the Points tab, its first row focused and the cursor there. */
async function openPoints(page: Page): Promise<void> {
  await run(page, "Points");
  await expect(header(page, "Series 1#0")).toBeFocused();
  await expectChosen(page, "Series 1#0");
}

async function press(page: Page, name: string): Promise<void> {
  await page.getByRole("button", { name }).focus();
  await page.keyboard.press("Enter");
}

test("c02_t11_f246_delete_and_correct_act_on_the_focused_point_before_the_cursor_reply", async ({
  page,
}) => {
  await openPoints(page);
  // The app core is slow to answer: the cursor it last reported is still the first point.
  await hold(page, "cursor_set");
  await header(page, "Series 1#3").focus();
  await expectChosen(page, "Series 1#3");
  await setField(page, "New value", "50");
  await press(page, "Correct value");
  await hears(page, "Series 1#3: 50, edited");
  // By the arrows: the table renders only the rows in view, and the form is below it.
  await header(page, "Series 1#3").focus();
  await page.keyboard.press("ArrowUp");
  await expect(header(page, "Series 1#2")).toBeFocused();
  await press(page, "Delete point");
  await hears(page, "Series 1#2 deleted. Series 1#3 selected.");
  await expect(header(page, "Series 1#0")).toHaveCount(1);
  // The late replies change nothing: the point stays the one the focus is on.
  await release(page, "cursor_set");
  await expect.poll(() => cursorRowOf(page)).toBe(2);
  await expectChosen(page, "Series 1#3");
});

const cursorRowOf = (page: Page) =>
  page.evaluate(
    () =>
      (
        Reflect.get(window, "__SONARITHM_MOCK__") as {
          cursor(): { row: number | null };
        }
      ).cursor().row,
  );

test("c02_t11_f246_a_late_points_command_never_takes_the_focus_from_another_row", async ({
  page,
}) => {
  await openPoints(page);
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await expect(palette).toBeVisible();
  await page.keyboard.type("Points");
  // Frames stop, so the command's move of the focus is still to come…
  await page.evaluate(() => {
    const real = window.requestAnimationFrame.bind(window);
    const waiting: FrameRequestCallback[] = [];
    window.requestAnimationFrame = (callback) => waiting.push(callback);
    Reflect.set(window, "__releaseFrames", () => {
      window.requestAnimationFrame = real;
      for (const callback of waiting) real(callback);
    });
  });
  await page.keyboard.press("Enter");
  await expect(palette).toHaveCount(0);
  // …when the person moves on to another row.
  await header(page, "Series 1#2").focus();
  await page.evaluate(async () => {
    (Reflect.get(window, "__releaseFrames") as () => void)();
    for (let i = 0; i < 12; i++) await new Promise(requestAnimationFrame);
  });
  await expect(header(page, "Series 1#2")).toBeFocused();
  await expectChosen(page, "Series 1#2");
  await press(page, "Delete point");
  await hears(page, "Series 1#2 deleted.");
});

test("c02_t11_f246_points_that_load_late_never_take_the_focus_from_another_control", async ({
  page,
}) => {
  await hold(page, "chart_points");
  await run(page, "Points");
  await expect(page.getByText("Loading points…")).toBeVisible();
  const table = page.getByRole("tab", { name: "Table" });
  await table.focus();
  await release(page, "chart_points");
  await expect(header(page, "Series 1#0")).toBeVisible();
  await page.evaluate(async () => {
    for (let i = 0; i < 12; i++) await new Promise(requestAnimationFrame);
  });
  await expect(points(page).locator(":focus")).toHaveCount(0);
});

/**
 * Starts again with the chart's sound made, as it is after opening a chart file, and opens
 * its points: the explorer's commands need a compiled spec.
 */
async function openCompiled(page: Page): Promise<void> {
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILED__", true);
  });
  await page.reload();
  await expect(
    page.getByRole("application", { name: /^Chart explorer/ }),
  ).toBeVisible();
  await openPoints(page);
}

test("c02_t11_f246_a_row_returned_to_after_the_cursor_moved_elsewhere_is_the_point_again", async ({
  page,
}) => {
  await openCompiled(page);
  await header(page, "Series 1#2").focus();
  await expectChosen(page, "Series 1#2");
  // The explorer's "Next", from the palette: the cursor goes on, the focus stays.
  await run(page, "Next at this level");
  await expectChosen(page, "Series 1#3");
  await expect(header(page, "Series 1#2")).toBeFocused();
  // Run again, it goes one further: the palette giving the focus back is not a move.
  await run(page, "Next at this level");
  await expectChosen(page, "Series 1#4");
  // Another cell of the same row, which the screen reader reads: that row is the point.
  await page.keyboard.press("ArrowRight");
  await expectChosen(page, "Series 1#2");
  await expect.poll(() => cursorRowOf(page)).toBe(2);

  // And from outside the table, back to the row the cursor has left.
  await page.getByRole("button", { name: "Delete point" }).focus();
  await page.evaluate(() => {
    (Reflect.get(window, "__SONARITHM_MOCK__") as HoldMock).moveCursor(
      4,
      "plot",
    );
  });
  await expectChosen(page, "Series 1#4");
  await header(page, "Series 1#2").focus();
  await expectChosen(page, "Series 1#2");
  await press(page, "Delete point");
  await hears(page, "Series 1#2 deleted. Series 1#3 selected.");
});

test("c02_t11_f246_a_palette_closed_without_a_command_leaves_the_row_it_returns_to", async ({
  page,
}) => {
  await openCompiled(page);
  await header(page, "Series 1#2").focus();
  await run(page, "Next at this level");
  await expectChosen(page, "Series 1#3");
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  // The screen reader reads the row the focus is back on, so that row is the point.
  await expect(header(page, "Series 1#2")).toBeFocused();
  await expectChosen(page, "Series 1#2");
});

test("c02_t11_f246_rows_numbered_anew_by_an_undo_keep_the_selected_point", async ({
  page,
}) => {
  await openPoints(page);
  await header(page, "Series 1#2").focus();
  await press(page, "Delete point");
  await expect(header(page, "Series 1#3")).toBeFocused();
  await expectChosen(page, "Series 1#3");
  // The undo brings #2 back above it: the row number that was #3's is #2's again.
  await page.getByRole("button", { name: "Delete point" }).focus();
  await undoElsewhere(page);
  await expect(page.getByText("6 of 6 points shown")).toBeVisible();
  await expectChosen(page, "Series 1#3");
  await press(page, "Delete point");
  await hears(page, "Series 1#3 deleted. Series 1#4 selected.");
  // The point that was brought back is still there, on the image too.
  await expect(page.getByText("5 of 5 points shown")).toBeVisible();
  await expect(page.locator('[data-point="Series 1#2"]')).toHaveCount(1);
});

test("c02_t11_f246_a_selected_point_that_is_gone_edits_no_other_point_and_says_so", async ({
  page,
}) => {
  await openPoints(page);
  await setField(page, "x", "Jul");
  await setField(page, "Value", "20");
  await press(page, "Add point");
  await header(page, "+e1").focus();
  await expectChosen(page, "+e1");
  const remove = page.getByRole("button", { name: "Delete point" });
  await remove.focus();
  await undoElsewhere(page);
  const gone = "+e1 is no longer in the chart. Select a point in the table.";
  await expect(form(page)).toContainText(gone);
  // The focus stays where it was, and a press edits no other point: it says why.
  await expect(remove).toBeFocused();
  const edits = async () =>
    (await commands(page)).filter((c) => c === "chart_point_edit").length;
  const before = await edits();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("alert").filter({ hasText: gone })).toHaveCount(
    1,
  );
  await setField(page, "New value", "50");
  await press(page, "Correct value");
  expect(await edits()).toBe(before);
  await expect(points(page).getByRole("row", { selected: true })).toHaveCount(
    0,
  );
  // A row chosen again is a point to edit again.
  await header(page, "Series 1#5").focus();
  await expectChosen(page, "Series 1#5");
});

/** The Status region's readout: the cursor's row, as the app core reports it. */
const readout = (page: Page) => page.locator("[data-cursor-readout] p");

test("c02_t11_f246_the_readout_follows_the_point_through_a_delete_and_an_undo", async ({
  page,
}) => {
  await openPoints(page);
  await header(page, "Series 1#1").focus();
  await expect(readout(page)).toHaveText("Data row 2");
  await press(page, "Delete point");
  await expect(header(page, "Series 1#2")).toBeFocused();
  await expectChosen(page, "Series 1#2");
  await expect(readout(page)).toHaveText("Data row 2");
  await page.getByRole("button", { name: "Delete point" }).focus();
  await undoElsewhere(page);
  await expect(readout(page)).toHaveText("Data row 3");
  await expectChosen(page, "Series 1#2");
  // The cursor followed its point; it did not move, so the delete is still the last thing said.
  await expect(polite(page)).toHaveText(
    "Series 1#1 deleted. Series 1#2 selected.",
  );
});

test("c02_t11_f246_the_table_and_the_plot_read_the_rows_again_after_an_undo_elsewhere", async ({
  page,
}) => {
  await openPoints(page);
  await header(page, "Series 1#2").focus();
  await press(page, "Delete point");
  await expectChosen(page, "Series 1#3");
  // The table shows the cursor's row: Series 1#3, whose value is 45.
  await page.getByRole("tab", { name: "Table" }).click();
  const rows = page.getByRole("grid", { name: "Rows of Readings" });
  const cursorRow = rows.getByRole("row", { selected: true });
  await expect(cursorRow.getByRole("rowheader")).toHaveText("3");
  await expect(cursorRow).toContainText("45");
  // The undo puts a row back above it: the row number changes, the point does not.
  await undoElsewhere(page);
  await expect(cursorRow.getByRole("rowheader")).toHaveText("4");
  await expect(cursorRow).toContainText("45");
  await expect(page.getByText("Rows 1 to 6 of 6")).toBeVisible();

  // The plot asks for its rows again too.
  await page.getByRole("tab", { name: "Plot" }).click();
  await expect(page.locator("[data-plot-cursor]")).toHaveAttribute(
    "data-cursor-x",
    "0.3",
  );
  const tiles = () =>
    page.evaluate(
      () =>
        (
          Reflect.get(window, "__SONARITHM_MOCK__") as {
            viewRanges(): unknown[];
          }
        ).viewRanges().length,
    );
  const before = await tiles();
  await page.getByRole("tab", { name: "Points" }).click();
  await header(page, "Series 1#0").focus();
  await press(page, "Delete point");
  await expectChosen(page, "Series 1#1");
  await page.getByRole("tab", { name: "Plot" }).click();
  await expect.poll(tiles).toBeGreaterThan(before);
  const shown = await tiles();
  await undoElsewhere(page);
  await expect.poll(tiles).toBeGreaterThan(shown);
  await expect(page.locator("[data-plot-cursor]")).toHaveAttribute(
    "data-cursor-x",
    "0.1",
  );
});

// A correction compiles the applied spec again (F-246; ADR-0017 "Chart points and edits").

/** A spec that reads the mock chart. */
const CHART_SPEC = JSON.stringify(
  {
    specVersion: "0.4",
    data: { source: { kind: "dataset", id: "mock-1" } },
    tracks: [
      {
        id: "line",
        mark: "glide",
        channels: { pitch: { field: "temperature" } },
      },
    ],
  },
  null,
  2,
);

/** Starts again with `text` as the session's spec and a Score of it loaded. */
async function openWithSpec(page: Page, text = CHART_SPEC) {
  await page.addInitScript((spec) => {
    Reflect.set(window, "__SONARITHM_MOCK_SPEC__", spec);
  }, text);
  await page.reload();
  await expect(
    page.getByRole("application", { name: /^Chart explorer/ }),
  ).toBeVisible();
  await openPoints(page);
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        loadScore(durationS: number): void;
      }
    ).loadScore(4);
  });
}

const compiles = async (page: Page) =>
  (await commands(page)).filter((c) => c === "compile").length;
const playedValues = (page: Page) =>
  page.evaluate(() =>
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        playedValues(): (number | null)[] | null;
      }
    ).playedValues(),
  );
const status = (page: Page) =>
  page.evaluate(
    () =>
      (
        Reflect.get(window, "__SONARITHM_MOCK__") as {
          transport(): { status: string };
        }
      ).transport().status,
  );
/** Longer than corrections must rest before the compile. */
const QUIET = 1_000;

async function correct(
  page: Page,
  id: string,
  value: string,
  /** The announcement log, which alone has the correction with speech off. */
  log: Locator | null = null,
) {
  // Rows off the screen are not rendered, and the form may have scrolled the table away.
  await points(page).evaluate((grid) => {
    grid.scrollIntoView();
  });
  await header(page, id).focus();
  await expectChosen(page, id);
  await setField(page, "New value", value);
  await listenFromNow(page);
  await press(page, "Correct value");
  const said = `${id}: ${value}, edited`;
  if (log === null) await hears(page, said);
  else await expect(log).toContainText(said);
}

test("c02_t11_f246_play_right_after_a_correction_has_the_new_value_and_keeps_playing", async ({
  page,
}) => {
  await openWithSpec(page);
  await correct(page, "Series 1#3", "50");
  await page.getByRole("button", { name: "Play", exact: true }).press("Enter");
  await expect.poll(() => playedValues(page)).toContain(50);
  expect(await compiles(page)).toBe(1);
  // No compile comes late and pauses what has just started.
  await page.waitForTimeout(QUIET);
  expect(await status(page)).toBe("playing");
  expect(await compiles(page)).toBe(1);
  // A success is not said: the correction is still the last thing said.
  await expect(polite(page)).toHaveText("Series 1#3: 50, edited");
});

// Corrections compile by themselves after a rest, so Play finds the compile either still to
// come or already under way. It is held back before the correction: a slow browser could take
// longer than the rest to get there, and find it done.
for (const [when, waiting] of [
  ["still_rests", 0],
  ["has_started", 1],
] as const) {
  test(`c02_t11_f246_stop_all_audio_wins_over_a_play_that_waits_for_the_compile_that_${when}`, async ({
    page,
  }) => {
    await openWithSpec(page);
    await page.evaluate(() => {
      (Reflect.get(window, "__SONARITHM_MOCK__") as HoldMock).hold("compile");
    });
    await correct(page, "Series 1#3", "50");
    const started = () =>
      page.evaluate(() =>
        (
          Reflect.get(window, "__SONARITHM_MOCK__") as {
            waiting(command: string): number;
          }
        ).waiting("compile"),
      );
    if (waiting > 0) await expect.poll(started).toBe(waiting);
    await page
      .getByRole("button", { name: "Play", exact: true })
      .press("Enter");
    // Play now waits for the held compile.
    await expect.poll(started).toBe(1);
    await page.waitForTimeout(200);
    expect(await commands(page)).not.toContain("transport_play");
    await run(page, "Stop all audio");
    await expect.poll(() => commands(page)).toContain("stop_all");
    await page.evaluate(() => {
      (Reflect.get(window, "__SONARITHM_MOCK__") as HoldMock).release(
        "compile",
      );
    });
    await expect.poll(() => compiles(page)).toBe(1);
    await page.waitForTimeout(300);
    expect(await commands(page)).not.toContain("transport_play");
    expect(await status(page)).not.toBe("playing");
  });
}

test("c02_t11_f246_a_burst_of_undos_compiles_once", async ({ page }) => {
  await openWithSpec(page);
  await correct(page, "Series 1#1", "50");
  await correct(page, "Series 1#2", "51");
  await correct(page, "Series 1#3", "52");
  await expect.poll(() => compiles(page)).toBeGreaterThan(0);
  await page.waitForTimeout(QUIET);
  const before = await compiles(page);
  await undoElsewhere(page);
  await undoElsewhere(page);
  await undoElsewhere(page);
  await expect.poll(() => compiles(page)).toBe(before + 1);
  await page.waitForTimeout(QUIET);
  expect(await compiles(page)).toBe(before + 1);
});

test("c02_t11_f246_the_compile_leaves_an_unapplied_draft_alone", async ({
  page,
}) => {
  await openWithSpec(page);
  await page.getByRole("tab", { name: "Spec" }).click();
  const editor = page.getByRole("textbox", { name: "Spec (JSON)" });
  await editor.focus();
  await page.keyboard.press(`${await primary(page)}+End`);
  await page.keyboard.type("draft");
  await expect(editor).toContainText("draft");
  const draft = await editor.textContent();
  await page.getByRole("tab", { name: "Points" }).click();
  await correct(page, "Series 1#3", "50");
  await expect.poll(() => compiles(page)).toBe(1);
  expect(await commands(page)).not.toContain("spec_set");
  await page.getByRole("tab", { name: "Spec" }).click();
  expect(await editor.textContent()).toBe(draft);
  await expect(
    page.getByRole("button", { name: "Load the current spec" }),
  ).toHaveCount(0);
});

test("c02_t11_f246_a_compile_that_fails_is_said_and_listed_and_the_correction_stays", async ({
  page,
}) => {
  await openWithSpec(page);
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_ERROR__", 1);
  });
  await correct(page, "Series 1#3", "50");
  await expect(
    page.locator('[data-announcer] [aria-live="assertive"]'),
  ).toHaveText(
    "The corrections are kept, but the spec could not be compiled with them. Playback and exports still have the old values. SNR-SPEC-032: The log scale has a value that is not above zero.",
  );
  await expect(
    points(page).getByRole("row", { name: /Series 1#3/ }),
  ).toContainText("50");
  await page.getByRole("tab", { name: "Diagnostics" }).click();
  await expect(page.getByText("SNR-SPEC-032").first()).toBeVisible();
  // Play still works, with the values from before.
  await page.getByRole("button", { name: "Play", exact: true }).press("Enter");
  await expect.poll(() => status(page)).toBe("playing");
  expect(await playedValues(page)).not.toContain(50);
});

test("c02_t11_f246_a_spec_of_other_data_is_not_compiled_again", async ({
  page,
}) => {
  await openWithSpec(page, CHART_SPEC.replace("mock-1", "d9"));
  await correct(page, "Series 1#3", "50");
  await page.waitForTimeout(QUIET);
  expect(await compiles(page)).toBe(0);
});

const PAUSED = "Playback paused to use the corrected values.";
const HELD =
  "Corrections are kept and will be heard after live monitoring stops.";

/**
 * Starts listening to a live stream, or ends it, as a person does. The setup replaces the
 * chart's spec, so Undo then brings that back: only so does a correction have a sound to
 * wait for while a stream is heard.
 */
async function monitor(page: Page, on: boolean): Promise<void> {
  if (!on) {
    await stopListening(page);
    return;
  }
  await startListening(page);
  await run(page, "Undo");
  await expect
    .poll(() =>
      page.evaluate(() =>
        (
          Reflect.get(window, "__SONARITHM_MOCK__") as {
            specText(): string | null;
          }
        ).specText(),
      ),
    )
    .not.toContain('"stream"');
}

/** Answers the question about the unsaved spec that listening has left. */
const dontSave = (page: Page) =>
  page
    .getByRole("alertdialog", { name: /^Save the changes to/ })
    .getByRole("button", { name: "Don't save" })
    .press("Enter");
const live = (page: Page) =>
  page.evaluate(
    () =>
      (
        Reflect.get(window, "__SONARITHM_MOCK__") as {
          transport(): { live: boolean };
        }
      ).transport().live,
  );

/** Keeps every text the polite and the assertive region hold from now on. */
async function listen(page: Page) {
  await page.evaluate(() => {
    const said: string[] = [];
    Reflect.set(window, "__SAID__", said);
    for (const region of document.querySelectorAll(
      "[data-announcer] [aria-live]",
    )) {
      new MutationObserver(() => {
        const text = region.textContent;
        if (text !== "") {
          said.push(`${region.getAttribute("aria-live") ?? ""}: ${text}`);
        }
      }).observe(region, {
        childList: true,
        characterData: true,
        subtree: true,
      });
    }
  });
  return async (text: string) =>
    (
      await page.evaluate(() => Reflect.get(window, "__SAID__") as string[])
    ).filter((said) => said.endsWith(text));
}

test("c02_t11_f246_a_correction_that_pauses_playback_says_so_once", async ({
  page,
}) => {
  await openWithSpec(page);
  const said = await listen(page);
  // Nothing plays: nothing about playback is said.
  await correct(page, "Series 1#1", "49");
  await expect.poll(() => compiles(page)).toBe(1);
  await page.waitForTimeout(200);
  expect(await said(PAUSED)).toEqual([]);

  await page.getByRole("button", { name: "Play", exact: true }).press("Enter");
  await expect.poll(() => status(page)).toBe("playing");
  await undoElsewhere(page);
  await undoElsewhere(page);
  await hears(page, PAUSED);
  expect(await status(page)).toBe("paused");
  await page.waitForTimeout(QUIET);
  expect(await said(PAUSED)).toEqual([`polite: ${PAUSED}`]);
});

test("c02_t11_f246_corrections_during_live_monitoring_wait_for_its_end", async ({
  page,
}) => {
  await openWithSpec(page);
  const said = await listen(page);
  await monitor(page, true);
  await correct(page, "Series 1#2", "51");
  await hears(page, HELD);
  await correct(page, "Series 1#3", "50");
  await page.waitForTimeout(QUIET);
  expect(await compiles(page)).toBe(0);
  expect(await live(page)).toBe(true);
  expect(await status(page)).toBe("playing");
  expect(await said(HELD)).toEqual([`polite: ${HELD}`]);

  await monitor(page, false);
  await expect.poll(() => compiles(page)).toBe(1);
  await page.waitForTimeout(QUIET);
  expect(await compiles(page)).toBe(1);
  expect(await said(HELD)).toHaveLength(1);
  // The compile paused nothing: the monitoring had ended.
  expect(await said(PAUSED)).toEqual([]);
  await page.getByRole("button", { name: "Play", exact: true }).press("Enter");
  await expect.poll(() => playedValues(page)).toContain(50);
});

// What follows a correction by itself comes 600 ms after it, and later still for a correction
// whose rows are read slowly: the two can then be announced at almost the same moment.
for (const readAfterMs of [0, 550, 600, 650]) {
  test(`a11y_17_a_correction_and_what_follows_it_are_both_announced_read_after_${String(readAfterMs)}_ms`, async ({
    page,
  }) => {
    await openWithSpec(page);
    await monitor(page, true);
    await header(page, "Series 1#2").focus();
    await expectChosen(page, "Series 1#2");
    await setField(page, "New value", "51");
    await page.getByRole("button", { name: "Correct value" }).focus();
    const shown = await page.evaluate(
      async ({ after, held }) => {
        const mock = Reflect.get(window, "__SONARITHM_MOCK__") as HoldMock;
        const region = document.querySelector(
          '[data-announcer] [aria-live="polite"]',
        );
        // Each text the region had, and for how long.
        const texts: { text: string; at: number; ms: number }[] = [];
        const watch = new MutationObserver(() => {
          const now = performance.now();
          const last = texts.at(-1);
          if (last?.ms === 0) last.ms = now - last.at;
          const text = region?.textContent ?? "";
          if (text !== "") texts.push({ text, at: now, ms: 0 });
        });
        if (region !== null) watch.observe(region, { childList: true });
        const wait = (ms: number) =>
          new Promise((done) => {
            setTimeout(done, ms);
          });
        mock.hold("chart_points");
        (document.activeElement as HTMLElement).click();
        await wait(after);
        mock.release("chart_points");
        for (let i = 0; i < 100; i++) {
          if (texts.some(({ text }) => text.includes(held))) break;
          await wait(50);
        }
        await wait(300);
        return texts;
      },
      { after: readAfterMs, held: HELD },
    );
    const all = shown.map(({ text }) => text);
    expect(all.join(" | ")).toContain("Series 1#2: 51, edited");
    expect(all.join(" | ")).toContain(HELD);
    // What was replaced stood for the 50 ms that a region needs (08 §4); timers may round
    // them down by one.
    for (const { text, ms } of shown.filter((each) => each.ms > 0)) {
      expect(ms, text).toBeGreaterThanOrEqual(49);
    }
  });
}

test("c02_t11_f246_another_project_opened_while_corrections_wait_is_not_compiled_for_them", async ({
  page,
}) => {
  await openWithSpec(page);
  await monitor(page, true);
  await correct(page, "Series 1#3", "50");
  await hears(page, HELD);
  // The app core has the other project, and has ended the monitoring, long before it
  // answers: longer than corrections rest.
  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_OPEN_DELAY__", 2_000);
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        drop(paths: string[]): void;
      }
    ).drop(["C:/work/other.sonarithm"]);
  });
  await dontSave(page);
  await expect.poll(() => live(page)).toBe(false);
  await page.waitForTimeout(1_500);
  expect(await compiles(page)).toBe(0);
  // Once it is here, only its own compile runs, as for any project opened.
  await expect.poll(() => compiles(page)).toBe(1);
  await page.waitForTimeout(QUIET);
  expect(await compiles(page)).toBe(1);
});

test("c02_t11_f246_closing_the_window_while_corrections_wait_compiles_nothing", async ({
  page,
}) => {
  await openWithSpec(page);
  await monitor(page, true);
  await correct(page, "Series 1#3", "50");
  await hears(page, HELD);
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as { requestClose(): void }
    ).requestClose();
  });
  await dontSave(page);
  await expect
    .poll(() =>
      page.evaluate(() =>
        (
          Reflect.get(window, "__SONARITHM_MOCK__") as { closing(): string[] }
        ).closing(),
      ),
    )
    .toContain("close");
  // The app core drops the live worker as it goes.
  await monitor(page, false);
  await page.waitForTimeout(QUIET);
  expect(await compiles(page)).toBe(0);
});

test("c02_t11_f246_with_speech_off_waits_and_pauses_are_only_logged_and_a_failure_is_spoken", async ({
  page,
}) => {
  await openWithSpec(page);
  const said = await listen(page);
  const log = page.locator('[role="log"][aria-label="Announcements"]');
  const logged = (text: string) =>
    log.getByRole("listitem").filter({ hasText: text });
  await run(page, "speech on or off");
  await expect.poll(() => said("Speech off")).toHaveLength(1);

  await monitor(page, true);
  // Connecting has shown the Streams tab.
  await page.getByRole("tab", { name: "Announcements" }).press("Enter");
  await correct(page, "Series 1#2", "51", log);
  await expect(logged(HELD)).toHaveCount(1);
  await monitor(page, false);
  await expect.poll(() => compiles(page)).toBe(1);

  await page.getByRole("button", { name: "Play", exact: true }).press("Enter");
  await expect.poll(() => status(page)).toBe("playing");
  await undoElsewhere(page);
  await expect(logged(PAUSED)).toHaveCount(1);

  await page.evaluate(() => {
    Reflect.set(window, "__SONARITHM_MOCK_COMPILE_ERROR__", 1);
  });
  await correct(page, "Series 1#3", "50", log);
  const FAILED =
    "SNR-SPEC-032: The log scale has a value that is not above zero.";
  await expect.poll(() => said(FAILED)).toHaveLength(1);
  expect((await said(FAILED))[0]).toMatch(
    /^assertive: The corrections are kept/,
  );
  await expect(logged(FAILED)).toHaveCount(1);
  // Neither polite text was spoken, not even late.
  expect(await said(HELD)).toEqual([]);
  expect(await said(PAUSED)).toEqual([]);
});

const HELD_CHANGE =
  "The change is kept and will be heard after live monitoring stops.";

/** Nothing compiled while the stream was heard, and once after it, said once. */
async function expectWaitsForLive(
  page: Page,
  said: (text: string) => Promise<string[]>,
  before: number,
) {
  await expect.poll(() => said(HELD_CHANGE)).toHaveLength(1);
  await page.waitForTimeout(QUIET);
  expect(await compiles(page)).toBe(before);
  expect(await live(page)).toBe(true);
  expect(await status(page)).toBe("playing");
  await monitor(page, false);
  await expect.poll(() => compiles(page)).toBe(before + 1);
  await page.waitForTimeout(QUIET);
  expect(await compiles(page)).toBe(before + 1);
  expect(await said(HELD_CHANGE)).toHaveLength(1);
}

test("b06_saving_a_project_with_a_soundfont_never_ends_live_sound", async ({
  page,
}) => {
  const spec = JSON.parse(CHART_SPEC) as Record<string, unknown>;
  await openWithSpec(
    page,
    JSON.stringify({
      ...spec,
      instruments: { lead: { kind: "soundfont", path: "lead.sf2" } },
    }),
  );
  const said = await listen(page);
  await monitor(page, true);
  const before = await compiles(page);
  await page.keyboard.press(`${await primary(page)}+S`);
  const dialog = page.getByRole("dialog", { name: "Save the project as" });
  await dialog.getByRole("textbox", { name: "File" }).fill("C:/work/first");
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expectWaitsForLive(page, said, before);
});

test("b06_relinking_a_file_never_ends_live_sound", async ({ page }) => {
  await page.evaluate(() => {
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        drop(paths: string[]): void;
      }
    ).drop(["C:/work/unavailable.sonarithm"]);
  });
  const relink = page.getByRole("button", {
    name: "Check and relink this file",
  });
  await expect(relink).toBeVisible();
  const said = await listen(page);
  await monitor(page, true);
  const before = await compiles(page);
  await relink.press("Enter");
  await page
    .getByRole("alertdialog")
    .or(page.getByRole("dialog"))
    .getByRole("button", { name: "Relink", exact: true })
    .press("Enter");
  await expectWaitsForLive(page, said, before);
});

for (const system of ["windows", "mac"] as const) {
  test(`f_295_the_first_and_the_last_cell_of_the_points_${system}`, async ({
    page,
  }) => {
    await seeSystem(page, system);
    await page.reload();
    await expect(
      page.getByRole("application", { name: /^Chart explorer/ }),
    ).toBeVisible();
    await run(page, "Points");
    const table = page.getByRole("grid", { name: "Points of Readings" });
    const key = system === "mac" ? "Meta" : "Control";
    const cells = table.getByRole("row").last().locator("[aria-colindex]");
    const header = table.getByRole("columnheader").nth(1);
    const start = table.getByRole("rowheader").first();
    for (const from of [start, header]) {
      await from.focus();
      await page.keyboard.press(`${key}+End`);
      await expect(cells.last()).toBeFocused();
    }
    for (const from of [cells.last(), header]) {
      await from.focus();
      await page.keyboard.press(`${key}+Home`);
      await expect(
        table.getByRole("row").nth(1).locator("[aria-colindex]").first(),
      ).toBeFocused();
    }
  });
}

for (const count of [6, 60]) {
  test(`f_295_a_row_outside_a_low_window_takes_the_focus_${String(count)}`, async ({
    page,
  }) => {
    // The table is above the window while the focus is in the forms below it, so its rows are
    // not on the page: the smallest window, with the text at 200 %.
    await page.addInitScript((rows) => {
      Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows, chart: true });
    }, count);
    await page.setViewportSize({ width: 640, height: 480 });
    await page.reload();
    await page.addStyleTag({ content: ":root { font-size: 200%; }" });
    await expect(
      page.getByRole("application", { name: /^Chart explorer/ }),
    ).toBeVisible();
    await openPoints(page);
    const below = page.getByRole("textbox", { name: "Export to" });
    const away = async () => {
      await below.focus();
      await below.evaluate((field) => {
        field.scrollIntoView({ block: "center" });
      });
      await expect(below).toBeInViewport();
    };
    const seen = async (id: string) => {
      await expect(header(page, id)).toBeFocused();
      await expect.poll(() => inView(page), id).toBe(true);
    };
    await away();
    await run(page, "Points");
    await seen("Series 1#0");
    await away();
    await run(page, "Next point of lowest confidence");
    await seen("Series 1#2");
    // The last row, then back to the first with the grid scrolled to its end.
    const last = `Series 1#${String(count - 1)}`;
    await page.evaluate((row) => {
      (Reflect.get(window, "__SONARITHM_MOCK__") as HoldMock).moveCursor(
        row,
        "plot",
      );
    }, count - 1);
    // Its row may not be on the page yet; the form names the point.
    await expect(form(page)).toContainText(`${last}: `);
    await away();
    await run(page, "Points");
    await seen(last);
    // After a delete, the row before it has the focus.
    await press(page, "Delete point");
    await seen(`Series 1#${String(count - 2)}`);
    await expectChosen(page, `Series 1#${String(count - 2)}`);
  });
}

for (const mouse of ["rests", "moves"] as const) {
  // WebKit makes a mouse move itself when the rows change under a resting mouse; React Aria
  // then no longer counts the keyboard as in use (F-295).
  const start = async (page: Page) => {
    await page.addInitScript((moves) => {
      Reflect.set(window, "__SONARITHM_MOCK_DATASET__", {
        rows: 60,
        chart: true,
      });
      if (!moves) return;
      const move = () => {
        if (Reflect.get(window, "__MOUSE_MOVES__") !== true) return;
        document.body.dispatchEvent(
          new PointerEvent("pointermove", {
            bubbles: true,
            pointerType: "mouse",
          }),
        );
      };
      for (const type of ["scroll", "focusin"]) {
        window.addEventListener(type, move, { capture: true });
      }
      new MutationObserver(move).observe(document, {
        subtree: true,
        childList: true,
      });
    }, mouse === "moves");
    await page.reload();
    await expect(
      page.getByRole("application", { name: /^Chart explorer/ }),
    ).toBeVisible();
    await openPoints(page);
  };
  /** From here on the mouse moves whenever something on the page does, if it moves. */
  const moveNow = (page: Page) =>
    page.evaluate(() => {
      Reflect.set(window, "__MOUSE_MOVES__", true);
    });
  const toLastRow = async (page: Page, id: string) => {
    await header(page, "Series 1#0").focus();
    await page.keyboard.press(`${await primary(page)}+End`);
    await page.keyboard.press("Home");
    await expect(header(page, id)).toBeFocused();
    await expect.poll(() => inView(page)).toBe(true);
  };
  const seen = async (page: Page, id: string) => {
    await expect(header(page, id)).toBeFocused();
    // React Aria's own scroll comes a frame later.
    await page.waitForTimeout(400);
    await expect.poll(() => inView(page)).toBe(true);
    await expect(page.locator("[data-focus-visible]:focus")).toHaveCount(1);
  };

  test(`f_295_a_point_put_back_above_the_focused_row_leaves_it_in_view_mouse_${mouse}`, async ({
    page,
  }) => {
    await start(page);
    await header(page, "Series 1#1").focus();
    await press(page, "Delete point");
    await expect(header(page, "Series 1#2")).toBeFocused();
    await toLastRow(page, "Series 1#59");
    await moveNow(page);
    await undoElsewhere(page);
    await expect(points(page)).toHaveAttribute("aria-rowcount", "61");
    await seen(page, "Series 1#59");
  });

  test(`f_295_the_neighbour_of_a_focused_point_that_goes_is_seen_mouse_${mouse}`, async ({
    page,
  }) => {
    await start(page);
    const form = page.getByRole("region", { name: "Add a point" });
    await form.getByRole("textbox", { name: "x", exact: true }).fill("60");
    await form.getByRole("textbox", { name: "Value" }).fill("5");
    await press(page, "Add point");
    await expect(points(page)).toHaveAttribute("aria-rowcount", "62");
    await toLastRow(page, "+e1");
    await moveNow(page);
    await undoElsewhere(page);
    await expect(points(page)).toHaveAttribute("aria-rowcount", "61");
    await seen(page, "Series 1#59");
  });

  test(`f_295_the_row_after_a_delete_shows_its_focus_mouse_${mouse}`, async ({
    page,
  }) => {
    await start(page);
    await toLastRow(page, "Series 1#59");
    await moveNow(page);
    await press(page, "Delete point");
    await seen(page, "Series 1#58");
  });
}
