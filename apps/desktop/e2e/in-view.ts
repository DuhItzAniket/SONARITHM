// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Page } from "@playwright/test";

/** Whether all of the focused item is inside the window and every region that scrolls. */
export const inView = (page: Page) =>
  page.evaluate(() => {
    const item = document.activeElement;
    if (item === null) return false;
    const at = item.getBoundingClientRect();
    if (at.top < -1 || at.bottom > window.innerHeight + 1) return false;
    // The page itself is the window, checked above. While a menu is open its `overflow` is
    // hidden, and its box is out of place if the page has scrolled.
    const page = document.documentElement;
    for (
      let p = item.parentElement;
      p !== null && p !== page;
      p = p.parentElement
    ) {
      if (getComputedStyle(p).overflowY === "visible") continue;
      const region = p.getBoundingClientRect();
      if (at.top < region.top - 1 || at.bottom > region.bottom + 1) {
        return false;
      }
    }
    return true;
  });
