// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

// The documentation site (C06-T05): accessible (A11Y-05, A11Y-25), usable with the keyboard,
// and without a request to any other place (ADR-0012).

import { readdirSync } from "node:fs";
import { join } from "node:path";

import { expect, test, type Page } from "@playwright/test";

import { seriousViolations } from "../e2e/axe.ts";

const root = join(import.meta.dirname, "../../../target/docs-site");
const pages = readdirSync(root, { recursive: true, encoding: "utf8" })
  .map((name) => name.replaceAll("\\", "/"))
  .filter((name) => name.endsWith(".html"))
  .sort();

/** Every request of `page` from now on, and every load the page's policy refused. */
function watch(page: Page): { requests: string[]; refused: string[] } {
  const seen = { requests: [] as string[], refused: [] as string[] };
  page.on("request", (request) => seen.requests.push(request.url()));
  page.on("console", (message) => {
    if (message.type() === "error") seen.refused.push(message.text());
  });
  return seen;
}

test("the site has its pages", () => {
  expect(pages).toContain("index.html");
  expect(pages).toContain("tutorials/quickstart.html");
  expect(pages.length).toBeGreaterThan(9);
});

for (const name of pages) {
  test(`${name}: accessible, and it loads nothing from elsewhere`, async ({
    page,
    baseURL,
  }) => {
    const seen = watch(page);
    await page.goto(`/${name}`);
    await page.evaluate(() => document.fonts.ready);
    await expect(page.locator("h1")).toHaveCount(1);
    expect(await seriousViolations(page)).toEqual([]);

    expect(seen.requests.length).toBeGreaterThan(3);
    for (const url of seen.requests) {
      expect(new URL(url).origin).toBe(new URL(baseURL ?? "").origin);
    }
    // The page's own styles pass its policy. A browser asks for /favicon.ico by itself.
    expect(seen.refused.filter((text) => !text.includes("favicon"))).toEqual(
      [],
    );
    const styled = await page.evaluate(
      () => getComputedStyle(document.body).fontFamily,
    );
    expect(styled).toContain("IBM Plex Sans");

    // Only boxes with a wide table scroll sideways, also in a narrow window at 400 % zoom.
    await page.setViewportSize({ width: 320, height: 640 });
    const wider = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    expect(wider).toBeLessThanOrEqual(0);
  });
}

test("dark, light and high contrast are accessible", async ({ page }) => {
  for (const media of [
    { colorScheme: "light" },
    { colorScheme: "dark" },
    { colorScheme: "light", contrast: "more" },
    { colorScheme: "dark", contrast: "more" },
  ] as const) {
    await page.emulateMedia(media);
    await page.goto("/how-to/live-osc.html");
    expect(await seriousViolations(page)).toEqual([]);
  }
});

test("the keyboard reaches the content first, then every link", async ({
  page,
}) => {
  await page.goto("/how-to/live-osc.html");
  await page.keyboard.press("Tab");
  const skip = page.getByRole("link", { name: "Skip to the content" });
  await expect(skip).toBeFocused();
  await expect(skip).toBeInViewport();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("main")).toBeFocused();
  // The next stop is in the content, and it can be seen that it has the focus.
  await page.keyboard.press("Tab");
  const focused = page.locator("main :focus");
  await expect(focused).toHaveCount(1);
  const outline = await focused.evaluate(
    (element) => getComputedStyle(element).outlineStyle,
  );
  expect(outline).toBe("solid");
});

test("a wide table scrolls with the keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto("/reference/error-codes.html");
  const box = page.getByRole("group", { name: /^Table 1:/ });
  await box.focus();
  await page.keyboard.press("ArrowRight");
  await expect
    .poll(() => box.evaluate((element) => element.scrollLeft))
    .toBeGreaterThan(0);
});

test("the pages say where you are and lead on", async ({ page }) => {
  await page.goto("/");
  const site = page.getByRole("navigation", { name: "Documentation" });
  await expect(
    site.getByRole("link", { name: "Home", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  await page
    .getByRole("navigation", { name: "Previous and next page" })
    .getByRole("link")
    .click();
  await expect(page).toHaveTitle(/^Quickstart.* – SONARITHM documentation$/);
  await expect(site.locator("[aria-current]")).toHaveText(/^Quickstart/);
});
