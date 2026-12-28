// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Page } from "@playwright/test";
import { expect } from "@playwright/test";

const URL = "ws://localhost:8080";

/** Runs a palette command by its name. */
async function run(page: Page, command: string): Promise<void> {
  const mac = await page.evaluate(() => navigator.userAgent.includes("Mac"));
  await page.keyboard.press(`${mac ? "Meta" : "Control"}+Shift+P`);
  await expect(
    page.getByRole("dialog", { name: "Command palette" }),
  ).toBeVisible();
  await page.keyboard.type(command);
  await page.keyboard.press("Enter");
}

const button = (page: Page) =>
  page
    .getByRole("group", { name: URL, exact: true })
    .getByRole("button", { name: "Listen live" });

/**
 * Connects to a live stream and listens to it, as a person does with the keyboard: for tests
 * about something else that need live sound. It leaves the Streams tab shown and the focus on
 * the stream's "Listen live", and the session's spec is the stream's.
 */
export async function startListening(page: Page): Promise<void> {
  await run(page, "Connect to a live stream");
  await page
    .getByRole("dialog", { name: "Connect to a live stream" })
    .getByRole("textbox", { name: "Address" })
    .fill(URL);
  await page.keyboard.press("Enter");
  const consent = page.getByRole("alertdialog", {
    name: "Connect to this source?",
  });
  await expect(consent.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(button(page)).toBeFocused();
  await page.evaluate(() => {
    const rows = Array.from({ length: 10 }, (_, i) => ({ t: i, v: i % 3 }));
    (
      Reflect.get(window, "__SONARITHM_MOCK__") as {
        arrive(id: string, rows: object[], overS: number): void;
      }
    ).arrive("s1", rows, 9);
  });
  await page.keyboard.press("Enter");
  await page
    .getByRole("dialog", { name: `Listen to ${URL}` })
    .getByRole("button", { name: "Listen live" })
    .press("Enter");
  await expect(button(page)).toBeFocused();
  await expect(button(page)).toHaveAttribute("aria-pressed", "true");
}

/** Ends the listening from the palette, which leaves the shown tab and the focus alone. */
export async function stopListening(page: Page): Promise<void> {
  await run(page, "Listen live");
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (
            Reflect.get(window, "__SONARITHM_MOCK__") as {
              transport(): { live: boolean };
            }
          ).transport().live,
      ),
    )
    .toBe(false);
}
