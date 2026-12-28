// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Locator, Page } from "@playwright/test";
import { expect } from "@playwright/test";

/**
 * Opens the command palette with its shortcut, and waits until its field has the focus: the
 * dialog can be visible before that, and keys pressed in between are not the field's (F-342).
 *
 * The app picks its bindings from the user agent (KB-07), and Playwright's WebKit has a Mac's,
 * so the shortcut has Cmd (Meta) there and Ctrl elsewhere, whatever system runs the test.
 */
export async function openPalette(page: Page): Promise<Locator> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+Shift+P`);
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await expect(palette.getByRole("searchbox")).toBeFocused();
  return palette;
}

/** Runs a palette command by its name, by keyboard; Enter is held for `hold` ms. */
export async function runCommand(
  page: Page,
  name: string,
  hold = 0,
): Promise<void> {
  await openPalette(page);
  await page.keyboard.type(name);
  await page.keyboard.press("Enter", { delay: hold });
}
