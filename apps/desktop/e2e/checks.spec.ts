// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The Checks tab (C05-T11; keyboard §5.10; ADR-0017 "Checks"; A11Y-05, A11Y-29, FR-083), by
// keyboard alone.
import type { Page } from "@playwright/test";
import { expect, test } from "@playwright/test";

import { seriousViolations } from "./axe.ts";
import { runCommand } from "./command-palette.ts";

/** Two tracks: the first repeats its pitch as pan, the second has pitches out of range. */
const SPEC = JSON.stringify({
  specVersion: "0.4",
  tracks: [
    {
      id: "warm",
      mark: "tone",
      channels: {
        pitch: { field: "temperature" },
        pan: { field: "temperature" },
      },
    },
    {
      id: "wide",
      mark: "tone",
      channels: {
        pitch: { field: "temperature", range: { hz: [40, 3000] } },
        loudness: { field: "temperature" },
      },
    },
  ],
});

const PAN = "Fix: no pan for warm, because it repeats the pitch";
const RANGE = "Fix: pitch range back to the default (400 to 1,400 hertz)";

interface Mock {
  specText(): string | null;
  compileElsewhere(): void;
}
const host = (page: Page) =>
  page.evaluateHandle(() => Reflect.get(window, "__SONARITHM_MOCK__") as Mock);
const spec = async (page: Page) =>
  JSON.parse(
    (await (await host(page)).evaluate((m) => m.specText())) ?? "null",
  ) as {
    specVersion: string;
    lint?: unknown;
    tracks: { channels: Record<string, unknown> }[];
  };
const set = (page: Page, name: string, value: number) =>
  page.evaluate(
    ([key, next]) => {
      Reflect.set(window, key, next);
    },
    [name, value] as const,
  );
const polite = (page: Page) =>
  page.locator('[data-announcer] [aria-live="polite"]');
const assertive = (page: Page) =>
  page.locator('[data-announcer] [aria-live="assertive"]');
const rows = (page: Page) =>
  page.getByRole("grid", { name: "Findings" }).getByRole("row");
const heading = (page: Page) => page.getByRole("heading", { name: "Findings" });
const button = (page: Page, name: string) => page.getByRole("button", { name });

/** The app takes keys once it is drawn. */
const started = (page: Page) =>
  expect(page.getByRole("tab", { name: "Checks" })).toBeVisible();

test.beforeEach(async ({ page }) => {
  await page.addInitScript((text) => {
    Reflect.set(window, "__SONARITHM_MOCK_SPEC__", text);
  }, SPEC);
  await page.goto("/e2e.html");
  await started(page);
});

/** Opens the tab from the palette and checks the spec; the focus is then on the first row. */
async function check(page: Page) {
  await runCommand(page, "Go to the checks");
  await expect(heading(page)).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(button(page, "Check now")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(rows(page)).toHaveCount(3);
  // "Check now" has done its work and goes; the focus goes to what it found.
  await expect(rows(page).first()).toBeFocused();
}

/** Moves from a row to the button with this name. */
async function toButton(page: Page, name: string) {
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("ArrowRight");
    if (await button(page, name).evaluate((b) => b === document.activeElement))
      return;
  }
  throw new Error(`Right Arrow does not reach "${name}"`);
}

test("FR-083: a finding is fixed by keyboard, is gone, and Undo brings it back", async ({
  page,
}) => {
  await check(page);
  await expect(rows(page).first()).toContainText("drives both pitch and pan");
  await expect(button(page, PAN)).toBeVisible();
  await toButton(page, PAN);
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText(
    "Fixed: no pan for warm, because it repeats the pitch. Spec applied. Compiled 1 track, 12.5 seconds.",
  );
  await expect(rows(page)).toHaveCount(2);
  // The focus stays in the list, on the finding that has taken its place.
  await expect(rows(page).first()).toBeFocused();
  expect((await spec(page)).tracks[0]?.channels).toEqual({
    pitch: { field: "temperature" },
  });

  await runCommand(page, "Undo");
  await expect(polite(page)).toContainText(`Undid spec change: ${PAN}`);
  await runCommand(page, "Go to the checks");
  await expect(heading(page)).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(rows(page)).toHaveCount(3);
});

test("a finding without a fix says so in words, and no button promises one", async ({
  page,
}) => {
  await set(page, "__SONARITHM_MOCK_NO_FIX__", 1);
  await check(page);
  await expect(rows(page).first()).toContainText("No automatic fix.");
  await expect(page.getByText("Looking for a fix…")).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^Fix:/ })).toHaveCount(0);
  // Loudness needs a decision about the data: nothing was looked for, so nothing is said.
  const loud = rows(page).filter({ hasText: "loudness carries data" });
  await expect(loud).not.toContainText("fix");
});

test("a fix that comes later moves nothing and is not announced", async ({
  page,
}) => {
  await set(page, "__SONARITHM_MOCK_FIXES_MS__", 3000);
  await check(page);
  // On the last row, below the ones whose buttons come.
  await page.keyboard.press("End");
  const last = rows(page).last();
  await expect(last).toBeFocused();
  await expect(page.getByText("Looking for a fix…")).toHaveCount(2);
  const said = [
    await polite(page).textContent(),
    await assertive(page).textContent(),
  ];
  const [box, name] = [
    await last.boundingBox(),
    await last.getAttribute("aria-label"),
  ];
  await expect(button(page, PAN)).toBeVisible({ timeout: 8000 });
  await expect(last).toBeFocused();
  expect(await last.boundingBox()).toEqual(box);
  expect(await last.getAttribute("aria-label")).toBe(name);
  expect([
    await polite(page).textContent(),
    await assertive(page).textContent(),
  ]).toEqual(said);
});

test("work on the fixes that an edit ends is no error, and starts again", async ({
  page,
}) => {
  await set(page, "__SONARITHM_MOCK_FIXES_MS__", 800);
  await check(page);
  await runCommand(page, "Presentation mode");
  await expect(polite(page)).toContainText("Presentation mode.");
  // The findings are the last compile's, and say so.
  await expect(
    page.getByText("The spec has changed since it was compiled."),
  ).toBeVisible();
  await expect(button(page, PAN)).toBeVisible();
  await expect(assertive(page)).toBeEmpty();
});

test("a fix that comes too late is refused, and the list is read again", async ({
  page,
}) => {
  await check(page);
  await expect(button(page, PAN)).toBeVisible();
  await toButton(page, PAN);
  // The app core compiles it again, and the page has not heard of it.
  await (
    await host(page)
  ).evaluate((m) => {
    m.compileElsewhere();
  });
  await page.keyboard.press("Enter");
  await expect(assertive(page)).toContainText(
    "Not changed: The spec or its Score has changed since this edit was worked out.",
  );
  expect((await spec(page)).tracks[0]?.channels.pan).toBeDefined();
  await expect(rows(page)).toHaveCount(3);
  await expect(button(page, PAN)).toBeVisible();
});

test("RFC-0004 §4: a rule is turned off for one track, with a reason", async ({
  page,
}) => {
  await check(page);
  await toButton(page, "Turn off SDR-27 for track warm…");
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", {
    name: "Turn off SDR-27 for track warm",
  });
  const reason = dialog.getByRole("textbox", { name: "Reason" });
  await expect(reason).toBeFocused();
  await expect(reason).toHaveAccessibleDescription(/written into the spec/);
  // This spec can hold it as it is.
  await expect(reason).not.toHaveAccessibleDescription(/raises the spec/);
  // Escape changes nothing and goes back to the button.
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(button(page, "Turn off SDR-27 for track warm…")).toBeFocused();
  expect((await spec(page)).lint).toBeUndefined();
  await page.keyboard.press("Enter");
  await expect(reason).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(reason).toHaveAccessibleDescription(/Say why, in a few words\./);
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.type("Left is cold.");
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("SDR-27 is off for track warm.");
  expect((await spec(page)).lint).toEqual({
    suppress: [{ rule: "SDR-27", track: "warm", reason: "Left is cold." }],
  });
  // The finding gives way to the note that it is off, with the reason.
  await expect(rows(page).first()).toContainText("Left is cold.");
  await expect(rows(page).first()).toBeFocused();
});

test("a spec of version 0.1 is raised with the first rule turned off, and one Undo takes back both", async ({
  page,
}) => {
  const old = JSON.stringify({ ...JSON.parse(SPEC), specVersion: "0.1" });
  await page.addInitScript((text) => {
    Reflect.set(window, "__SONARITHM_MOCK_SPEC__", text);
  }, old);
  await page.reload();
  await started(page);
  await check(page);
  await toButton(page, "Turn off SDR-27 for track warm…");
  await page.keyboard.press("Enter");
  const reason = page.getByRole("textbox", { name: "Reason" });
  await expect(reason).toHaveAccessibleDescription(
    /This also raises the spec to version 0\.2\.$/,
  );
  await page.keyboard.type("Left is cold.");
  await page.keyboard.press("Enter");
  await expect(polite(page)).toContainText("SDR-27 is off for track warm.");
  expect((await spec(page)).specVersion).toBe("0.2");
  await runCommand(page, "Undo");
  await expect(polite(page)).toContainText(
    "Undid spec change: Turn off SDR-27 for track warm",
  );
  expect(await spec(page)).toEqual(JSON.parse(old));
});

test("a rule's text opens, is marked as English, and gives the focus back", async ({
  page,
}) => {
  await check(page);
  await toButton(page, "About SDR-27");
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Design rule SDR-27" });
  await expect(dialog).toHaveAccessibleDescription(
    /Evidence from studies\..*redundant spatial encodings.*Nees & Walker 2007/s,
  );
  await expect(dialog.locator('[lang="en"]')).toHaveCount(2);
  expect(await seriousViolations(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(button(page, "About SDR-27")).toBeFocused();
});

// The editor has never been open here. In development it then mounts twice (StrictMode), and
// once the first of the two took the focus with it. As far as we know the installed app was
// not affected, because it mounts once; nobody has looked there yet (the real-app walk).
test("Enter on a finding goes to its place in the spec", async ({ page }) => {
  await check(page);
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("textbox", { name: "Spec (JSON)" }),
  ).toBeFocused();
  await expect(polite(page)).toContainText("SNR-LINT-005");
});

test("the experimental rules are one switch, and off leaves no trace", async ({
  page,
}) => {
  await check(page);
  await page.keyboard.press("Tab");
  const experimental = page.getByRole("switch", { name: "Experimental rules" });
  await expect(experimental).toBeFocused();
  await expect(experimental).toHaveAccessibleDescription(/not tested/);
  await page.keyboard.press("Space");
  await expect(polite(page)).toContainText("Experimental rules are on.");
  await expect(experimental).toBeChecked();
  expect((await spec(page)).lint).toEqual({ experimental: true });
  await page.keyboard.press("Space");
  await expect(experimental).not.toBeChecked();
  expect((await spec(page)).lint).toBeUndefined();
});

test("the tab passes axe, and fits a narrow window", async ({ page }) => {
  await check(page);
  await expect(button(page, RANGE)).toBeVisible();
  expect(await seriousViolations(page)).toEqual([]);
  await page.setViewportSize({ width: 320, height: 640 });
  await button(page, RANGE).scrollIntoViewIfNeeded();
  await expect(button(page, RANGE)).toBeVisible();
  const list = page.getByRole("grid", { name: "Findings" });
  expect(
    await list.evaluate((e) => e.scrollWidth - e.clientWidth),
  ).toBeLessThanOrEqual(0);
});
