// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { RefObject } from "react";

/** Long enough for a closing dialog to give the focus back to the control that opened it. */
const SETTLED_MS = 150;

/**
 * Focuses what `find` finds if the control that had the focus has gone, so the focus never
 * falls to the page (KB-05). It waits for the dialogs to close first, and leaves a focus
 * that is still somewhere alone.
 */
export function focusIfLost(find: () => HTMLElement | null): void {
  setTimeout(() => {
    const { activeElement } = document;
    if (activeElement !== null && activeElement !== document.body) return;
    const target = find();
    target?.focus();
    // The Project region may be collapsed or, in a narrow window, not shown.
    if (target === null || document.activeElement !== target) {
      document.querySelector("main")?.focus();
    }
  }, SETTLED_MS);
}

/**
 * Focuses `target` if the control that had the focus has gone, as a recovered or relinked
 * item's button does.
 */
export function keepFocusOn(target: RefObject<HTMLElement | null>): void {
  focusIfLost(() => target.current);
}
