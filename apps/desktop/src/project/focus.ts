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

/** How many frames after a dialog has gone the focus is back where it was: one, and spare. */
const GIVEN_BACK_FRAMES = 3;
/** How long to wait for a dialog to go: after that the person has another one open. */
const DIALOG_GONE_MS = 3000;

/**
 * Focuses what `find` finds once the dialog that is closing has given the focus back. It
 * watches for that instead of guessing a time: on a slow computer the dialog gives the
 * focus back late, and would take it away again. A key or a press that comes first wins:
 * the person has gone on, and keeps the focus.
 */
export function focusAfterDialog(find: () => HTMLElement | null): void {
  const until = performance.now() + DIALOG_GONE_MS;
  const dialogOpen = () =>
    document.querySelector('[role="dialog"], [role="alertdialog"]') !== null;
  let frames = 0;
  const done = new AbortController();
  const wentOn = () => {
    // While the dialog is there, a key still goes to it. This looks at the page and not at
    // `frames`: a key can come before the first frame without the dialog.
    if (!dialogOpen()) done.abort();
  };
  for (const kind of ["keydown", "pointerdown"]) {
    window.addEventListener(kind, wentOn, {
      capture: true,
      signal: done.signal,
    });
  }
  const attempt = () => {
    if (done.signal.aborted) return;
    if (!dialogOpen()) frames += 1;
    // Another dialog has opened since: the focus is its business now.
    else if (frames > 0) {
      done.abort();
      return;
    }
    const target = frames >= GIVEN_BACK_FRAMES ? find() : null;
    if (target === null && performance.now() < until) {
      requestAnimationFrame(attempt);
      return;
    }
    done.abort();
    target?.focus();
  };
  requestAnimationFrame(attempt);
}

/**
 * Focuses `target` if the control that had the focus has gone, as a recovered or relinked
 * item's button does.
 */
export function keepFocusOn(target: RefObject<HTMLElement | null>): void {
  focusIfLost(() => target.current);
}
