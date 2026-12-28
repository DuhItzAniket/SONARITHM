// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The mode switch (B05-T06; SDR-36, A11Y-08; sound-design §2; ADR-0017 "Mode changes"): a
// change is one undoable spec edit, said by the app core with E-MODE and logged, and the
// Status region always shows the mode.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";

const SPEC = JSON.stringify(
  {
    specVersion: "0.4",
    data: { source: { kind: "dataset", id: "mock-1" } },
    tracks: [
      {
        id: "temperature",
        mark: "tone",
        channels: { pitch: { field: "temperature" } },
      },
    ],
  },
  null,
  2,
);

interface Mock {
  specText(): string | null;
}

const spec = async (
  page: Page,
): Promise<{ mode?: unknown; music?: unknown }> => {
  const host = await page.evaluateHandle(
    () => Reflect.get(window, "__SONARITHM_MOCK__") as Mock,
  );
  const text = await host.evaluate((m) => m.specText());
  return JSON.parse(text ?? "{}") as { mode?: unknown; music?: unknown };
};
const specMode = async (page: Page): Promise<unknown> =>
  (await spec(page)).mode;
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const log = (page: Page) =>
  page.getByRole("log", { name: "Announcements" }).getByRole("listitem");
const inspector = (page: Page) =>
  page.getByRole("complementary", { name: "Inspector" });
const status = (page: Page) => page.getByTestId("mode-status");

async function primary(page: Page): Promise<"Meta" | "Control"> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  return mac ? "Meta" : "Control";
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript((text) => {
    Reflect.set(window, "__SONARITHM_MOCK_SPEC__", text);
    Reflect.set(window, "__SONARITHM_MOCK_DATASET__", { rows: 100 });
  }, SPEC);
  await page.goto("/e2e.html");
  await expect(
    inspector(page).getByRole("button", { name: "Mode" }),
  ).toBeVisible();
});

test("sdr_36_the_mode_switch_by_keyboard_is_said_logged_and_undoable", async ({
  page,
}) => {
  // The Status region always shows the mode; a spec without one is in analysis.
  await expect(status(page)).toHaveText("Analysis mode");
  const header = inspector(page).getByRole("button", { name: "Mode" });
  await header.focus();
  await page.keyboard.press("Enter");
  await expect(header).toHaveAttribute("aria-expanded", "true");
  const group = inspector(page).getByRole("radiogroup", { name: "Mode" });
  // With the radio that has the focus, and not with the group too: NVDA read it twice (F-309).
  await expect(group).toHaveAccessibleDescription("");
  await expect(
    group.getByRole("radio", { name: "Analysis" }),
  ).toHaveAccessibleDescription(
    /^Analysis: pitch is continuous, for reading exact values\. Default \(SDR-36\)\.$/,
  );
  const analysis = group.getByRole("radio", { name: "Analysis" });
  await expect(analysis).toBeChecked();

  // Tab reaches the checked radio; an arrow chooses the next mode, as one edit.
  await page.keyboard.press("Tab");
  await expect(analysis).toBeFocused();
  await page.keyboard.press("ArrowDown");
  const presentation = group.getByRole("radio", { name: "Presentation" });
  await expect(presentation).toBeChecked();
  await expect.poll(() => specMode(page)).toBe("presentation");
  // Said once, by the app core (with E-MODE), and logged.
  await expect(polite(page)).toHaveText("Presentation mode.");
  await expect(log(page).last()).toHaveText(/Presentation mode\./);
  await expect(status(page)).toHaveText("Presentation mode");
  await expect(presentation).toHaveAccessibleDescription(
    "Presentation: for an audience. Musical settings may change how values sound.",
  );

  // Undo, outside a text field, steps the spec back; the app core says the old mode again.
  // The log also keeps the UI's own "Undid spec change" (B04 announcement log), so look for
  // the mode's line, not the last one.
  await page.keyboard.press(`${await primary(page)}+z`);
  await expect.poll(() => specMode(page)).toBeUndefined();
  await expect(log(page).filter({ hasText: /^Analysis mode\./ })).toHaveCount(
    1,
  );
  await expect(status(page)).toHaveText("Analysis mode");
  await expect(analysis).toBeChecked();

  expect(await seriousViolations(page)).toEqual([]);
});

test("sdr_36_the_palette_sets_the_mode_and_says_nothing_when_it_is_already_set", async ({
  page,
}) => {
  const openPalette = async () => {
    await page.keyboard.press(`${await primary(page)}+Shift+P`);
    await expect(
      page.getByRole("dialog", { name: "Command palette" }),
    ).toBeVisible();
  };
  await openPalette();
  await page.keyboard.type("Monitoring mode");
  await page.keyboard.press("Enter");
  await expect.poll(() => specMode(page)).toBe("monitoring");
  await expect(status(page)).toHaveText("Monitoring mode");
  const monitoring = log(page).filter({ hasText: /^Monitoring mode\./ });
  await expect(monitoring).toHaveCount(1);

  // The same mode again is no edit: no mode change is recorded or said. (The palette's own
  // announcements are logged too, so count the mode's lines, not all of them.)
  await openPalette();
  await page.keyboard.type("Monitoring mode");
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeHidden();
  await page.waitForTimeout(300);
  await expect(monitoring).toHaveCount(1);
  expect(await specMode(page)).toBe("monitoring");
});

test("sdr_10_leaving_presentation_takes_the_scale_with_it_and_undo_brings_it_back", async ({
  page,
}) => {
  const music = { quantize: { scale: "C major pentatonic" } };
  await page.addInitScript(
    (text) => {
      Reflect.set(window, "__SONARITHM_MOCK_SPEC__", text);
    },
    JSON.stringify({
      ...(JSON.parse(SPEC) as object),
      mode: "presentation",
      music,
    }),
  );
  await page.goto("/e2e.html");
  const removed =
    "The scale was removed, because only Presentation mode has one. Undo brings it back.";
  const header = inspector(page).getByRole("button", { name: "Mode" });
  await header.press("Enter");
  const analysis = inspector(page).getByRole("radio", { name: "Analysis" });
  const presentation = inspector(page).getByRole("radio", {
    name: "Presentation",
  });
  const undone = async (times: number) => {
    await page.keyboard.press(`${await primary(page)}+z`);
    await expect
      .poll(() => spec(page))
      .toMatchObject({
        mode: "presentation",
        music,
      });
    await expect(presentation).toBeChecked();
    await expect(log(page).filter({ hasText: removed })).toHaveCount(times);
  };

  // The switch. The app core says the mode, then what went with it is said.
  await expect(presentation).toBeChecked();
  await presentation.focus();
  await page.keyboard.press("ArrowUp");
  await expect(analysis).toBeChecked();
  await expect.poll(() => specMode(page)).toBe("analysis");
  expect((await spec(page)).music).toBeUndefined();
  await expect(polite(page)).toContainText(removed);
  const said = await log(page).allTextContents();
  const place = (text: string) => said.findIndex((one) => one.includes(text));
  expect(place("Analysis mode.")).toBeGreaterThanOrEqual(0);
  expect(place("Analysis mode.")).toBeLessThan(place(removed));
  await undone(1);

  // The reset: analysis is the default.
  await inspector(page)
    .getByRole("button", { name: "Reset Mode to default" })
    .press("Enter");
  await expect(polite(page)).toContainText(
    `Reset to default: Mode. ${removed}`,
  );
  expect(await spec(page)).not.toHaveProperty("mode");
  expect(await spec(page)).not.toHaveProperty("music");
  await undone(2);

  // The palette.
  await page.keyboard.press(`${await primary(page)}+Shift+P`);
  await page.keyboard.type("Monitoring mode");
  await page.keyboard.press("Enter");
  await expect.poll(() => specMode(page)).toBe("monitoring");
  expect((await spec(page)).music).toBeUndefined();
  await expect(log(page).filter({ hasText: removed })).toHaveCount(3);
});
