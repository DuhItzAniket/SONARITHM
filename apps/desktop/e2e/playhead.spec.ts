// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The playhead in the plot (B04-T04; ADR-0017 "playhead_map"): it stands at the x value that
// is heard, which the app core knows and the share of the time does not tell; it moves
// without a word, and is not there when these data are not what is heard.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { expectNoSeriousViolations } from "./axe.ts";
import { startListening, stopListening } from "./live.ts";

interface Mock {
  loadScore(durationS: number): void;
  setPath(path: { t: number[]; x: number[] } | null): void;
  moveCursor(row: number, origin: "plot" | "nav"): unknown;
}

const host = (page: Page) =>
  page.evaluateHandle(() => Reflect.get(window, "__SONARITHM_MOCK__") as Mock);
const head = (page: Page) => page.locator("[data-plot-playhead]");
const cross = (page: Page) => page.locator("[data-plot-cursor]");
const left = async (page: Page, of: "playhead" | "cursor") =>
  page.locator(`[data-plot-${of}]`).evaluate((line) => {
    return Number(/translateX\((.+)px\)/.exec(line.style.transform)?.[1]);
  });

/** The first 400 of the 1,000 rows play in the first second of ten. */
const UNEVEN = { t: [0, 1, 10], x: [0, 40, 99.9] };

async function load(page: Page, path: typeof UNEVEN | null, durationS = 10) {
  await (
    await host(page)
  ).evaluate(
    (mock, [next, seconds]) => {
      mock.setPath(next);
      mock.loadScore(seconds);
    },
    [path, durationS] as const,
  );
}

/** Goes to `seconds` in the Score as a user does. */
async function goTo(page: Page, seconds: string) {
  const button = page.getByRole("button", { name: "Go to time" });
  // Once the page knows that there is a Score.
  await expect(button).toBeEnabled();
  await button.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Go to a time" });
  await dialog.getByRole("textbox").fill(seconds);
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
}

test.beforeEach(async ({ page }) => {
  // 1,000 rows: x (time) runs from 0 to 99.9 s in the mock host.
  await page.addInitScript(() => {
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 1000 });
  });
  await page.goto("/e2e.html");
  await page.getByRole("tab", { name: "Plot" }).click();
  await expect(page.getByRole("img", { name: /temperature/ })).toBeVisible();
});

test("b04_t04_the_playhead_stands_at_the_x_value_that_is_heard", async ({
  page,
  browserName,
}) => {
  await expect(head(page)).toBeHidden();
  await load(page, UNEVEN);
  await expect(head(page)).toBeVisible();
  await goTo(page, "1");
  // At one second of ten row 400 is heard: where the cursor on it is.
  await (await host(page)).evaluate((mock) => mock.moveCursor(400, "plot"));
  await expect(cross(page)).toBeVisible();
  await expect
    .poll(async () =>
      Math.abs((await left(page, "playhead")) - (await left(page, "cursor"))),
    )
    .toBeLessThan(1);
  await expectNoSeriousViolations(page, browserName);
  // Presentational: no name, no Tab stop.
  await expect(head(page)).not.toHaveAttribute("tabindex");

  // Zoomed to another part it is out of sight, and back after a reset.
  const zoom = page.getByRole("toolbar", { name: "Plot view" });
  await zoom.getByRole("button", { name: "Zoom in" }).press("Enter");
  // To the end of the data, which is past the line at 40.
  for (let i = 0; i < 3; i += 1) {
    await zoom.getByRole("button", { name: "Pan right" }).press("Enter");
  }
  await expect(head(page)).toBeHidden();
  await zoom.getByRole("button", { name: "Reset zoom" }).press("Enter");
  await expect(head(page)).toBeVisible();
});

test("b04_t04_the_playhead_moves_in_silence_also_with_reduced_motion", async ({
  page,
}) => {
  // The person started it, so it moves with reduced motion too (design-language §9).
  await page.emulateMedia({ reducedMotion: "reduce" });
  await load(page, null);
  await expect(head(page)).toBeVisible();
  const log = page
    .getByRole("log", { name: "Announcements" })
    .getByRole("listitem");
  const said = await log.count();
  await page.getByRole("button", { name: "Play", exact: true }).press("Enter");
  await expect(
    page.getByRole("button", { name: "Pause", exact: true }),
  ).toBeVisible();
  const places = new Set<number>();
  for (let i = 0; i < 6; i += 1) {
    places.add(await left(page, "playhead"));
    await page.waitForTimeout(60);
  }
  expect(places.size).toBeGreaterThan(3);
  expect([...places]).toEqual([...places].sort((a, b) => a - b));
  expect(await log.count()).toBe(said);
});

test("b04_t04_there_is_no_playhead_when_these_data_are_not_heard", async ({
  page,
}) => {
  await load(page, UNEVEN);
  await expect(head(page)).toBeVisible();
  // A live stream instead: the app core gives no rows.
  await startListening(page);
  await expect(page.getByRole("button", { name: /^Speed:/ })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await expect(head(page)).toBeHidden();
  // Nothing is loaded once listening has ended.
  await stopListening(page);
  await expect(head(page)).toBeHidden();
  // A Score of other data.
  await load(page, { t: [], x: [] });
  await expect(page.getByRole("button", { name: "Go to time" })).toBeEnabled();
  await page.waitForTimeout(300);
  await expect(head(page)).toBeHidden();
  // These data again: a plot that is opened asks which x value plays when.
  await (
    await host(page)
  ).evaluate((mock, next) => {
    mock.setPath(next);
  }, UNEVEN);
  await page.getByRole("tab", { name: "Table" }).click();
  await page.getByRole("tab", { name: "Plot" }).click();
  await expect(head(page)).toBeVisible();
  // Off with the visual modality, as the cursor is (V, B03-T09).
  await page.getByRole("application", { name: /^Chart explorer/ }).focus();
  await page.keyboard.press("v");
  await expect(head(page)).toBeHidden();
});

test("b04_t04_a_plot_opened_while_paused_knows_where_playback_is", async ({
  page,
}) => {
  await load(page, UNEVEN);
  await goTo(page, "1");
  await expect(head(page)).toBeVisible();
  const before = await left(page, "playhead");
  expect(before).toBeGreaterThan(10);
  await page.getByRole("tab", { name: "Table" }).click();
  await expect(head(page)).toHaveCount(0);
  await page.getByRole("tab", { name: "Plot" }).click();
  await expect(head(page)).toBeVisible();
  expect(Math.abs((await left(page, "playhead")) - before)).toBeLessThan(1);
});
