// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Page } from "@playwright/test";

/**
 * No animation frame comes from now on, as if the next one took long. Returns what lets them
 * come again; it waits until those that were due have run.
 */
export async function holdFrames(page: Page): Promise<() => Promise<void>> {
  await page.evaluate(() => {
    const real = window.requestAnimationFrame.bind(window);
    const waiting: FrameRequestCallback[] = [];
    window.requestAnimationFrame = (callback) => waiting.push(callback);
    Reflect.set(window, "__releaseFrames", async () => {
      window.requestAnimationFrame = real;
      for (const callback of waiting) real(callback);
      for (let i = 0; i < 3; i++) await new Promise(real);
    });
  });
  return () =>
    page.evaluate(() =>
      (Reflect.get(window, "__releaseFrames") as () => Promise<void>)(),
    );
}
