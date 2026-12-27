// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Page } from "@playwright/test";

/**
 * Makes the page's next load see a Mac, or Windows: what the app and React Aria ask to choose
 * their keys. Playwright's WebKit has a Mac's user agent and the real system's platform. It
 * shows which keys the code binds, not how a real Mac sends them.
 */
export async function seeSystem(
  page: Page,
  system: "mac" | "windows",
): Promise<void> {
  await page.addInitScript((mac) => {
    const own = {
      platform: mac ? "MacIntel" : "Win32",
      userAgent: mac ? "Macintosh; Intel Mac OS X" : "Windows NT 10.0",
      userAgentData: undefined,
    };
    for (const [key, value] of Object.entries(own)) {
      Object.defineProperty(navigator, key, { get: () => value });
    }
  }, system === "mac");
}
