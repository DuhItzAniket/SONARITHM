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
    // Some browsers leave the focus on a button that has been disabled under it.
    if (
      activeElement !== null &&
      activeElement !== document.body &&
      !activeElement.matches(":disabled")
    ) {
      return;
    }
    const target = find();
    target?.focus();
    // The Project region may be collapsed or, in a narrow window, not shown.
    if (target === null || document.activeElement !== target) {
      document.querySelector("main")?.focus();
    }
  }, SETTLED_MS);
}

/** Focuses what `find` finds once the dialog that is closing has given the focus back. */
export function focusAfterDialog(find: () => HTMLElement | null): void {
  setTimeout(() => {
    find()?.focus();
  }, SETTLED_MS);
}

/**
 * Focuses `target` if the control that had the focus has gone, as a recovered or relinked
 * item's button does.
 */
export function keepFocusOn(target: RefObject<HTMLElement | null>): void {
  focusIfLost(() => target.current);
}
