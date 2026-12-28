// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { RefObject } from "react";

/**
 * How long the focus has to be nowhere before it counts as lost: a dialog that closes gives
 * it back only after it has left the page (up to about 80 ms after, as measured in WebKit).
 */
const LOST_MS = 150;
/** How long to watch for a focus that gets lost. */
const WATCH_MS = 1500;
/** After this, and this many frames, a dialog that has gone gives no focus back. */
const NOT_GIVEN_BACK_MS = 250;
const NOT_GIVEN_BACK_FRAMES = 10;
/** How long to wait for a dialog to go: after that the person has another one open. */
const DIALOG_GONE_MS = 3000;

const dialogOpen = () =>
  document.querySelector('[role="dialog"], [role="alertdialog"]') !== null;

/** Whether the focus is nowhere, or on a button that was disabled under it. */
function focusLost(): boolean {
  const { activeElement } = document;
  return (
    activeElement === null ||
    activeElement === document.body ||
    activeElement.matches(":disabled")
  );
}

/**
 * Focuses `target`, also in a toolbar that was used before. Such a toolbar gives a focus that
 * comes from outside to the control that had it last (React Aria), once, and so the second
 * try stays (F-329).
 */
function focusOn(target: HTMLElement): void {
  target.focus();
  if (document.activeElement !== target) target.focus();
}

/** Ends the watch of the last {@link focusIfLost}: one loss of the focus has one answer. */
let endWatch: () => void = () => undefined;

/**
 * Focuses what `find` finds if the control that had the focus has gone, so the focus never
 * falls to the page (KB-05). A closing dialog may still give it back, so it waits until the
 * focus has been nowhere for a while; a focus that is somewhere is left alone. A key or a
 * press while it is somewhere ends the watch: the person has gone on, and a later loss is
 * for another reason.
 */
export function focusIfLost(find: () => HTMLElement | null): void {
  endWatch();
  const done = new AbortController();
  endWatch = () => {
    done.abort();
  };
  const wentOn = () => {
    if (!focusLost()) done.abort();
  };
  for (const kind of ["keydown", "pointerdown"]) {
    window.addEventListener(kind, wentOn, {
      capture: true,
      signal: done.signal,
    });
  }
  const start = performance.now();
  let since: number | null = null;
  const look = () => {
    if (done.signal.aborted) return;
    const now = performance.now();
    since = focusLost() ? (since ?? now) : null;
    if (since !== null && now - since >= LOST_MS) {
      done.abort();
      const target = find();
      if (target !== null) focusOn(target);
      // The Project region may be collapsed or, in a narrow window, not shown.
      if (target === null || document.activeElement !== target) {
        // Its tab, not the region itself, all of which NVDA would read (F-308).
        document
          .querySelector<HTMLElement>(
            'main [role="tab"][aria-selected="true"], main:not(:has([role="tab"]))',
          )
          ?.focus();
      }
    } else if (now - start < WATCH_MS || since !== null) {
      requestAnimationFrame(look);
    } else {
      done.abort();
    }
  };
  requestAnimationFrame(look);
}

/**
 * Focuses what `find` finds once the dialog that is closing has given the focus back. It
 * waits for that to happen instead of guessing a time: a dialog that gives the focus back
 * later would take it away again. A key or a press that comes first wins: the person has
 * gone on, and keeps the focus.
 */
export function focusAfterDialog(find: () => HTMLElement | null): void {
  const start = performance.now();
  let goneAt: number | null = null;
  let frames = 0;
  let givenBack = false;
  const done = new AbortController();
  const options = { capture: true, signal: done.signal };
  const wentOn = () => {
    // While the dialog is there, a key still goes to it.
    if (!dialogOpen()) done.abort();
  };
  window.addEventListener("keydown", wentOn, options);
  window.addEventListener("pointerdown", wentOn, options);
  window.addEventListener(
    "focusin",
    () => {
      if (!dialogOpen()) givenBack = true;
    },
    options,
  );
  const look = () => {
    if (done.signal.aborted) return;
    const now = performance.now();
    if (dialogOpen()) {
      // Another dialog has opened since: the focus is its business now.
      if (goneAt !== null || now - start > DIALOG_GONE_MS) done.abort();
    } else {
      goneAt ??= now;
      frames += 1;
      const settled =
        givenBack ||
        (now - goneAt >= NOT_GIVEN_BACK_MS && frames >= NOT_GIVEN_BACK_FRAMES);
      const target = settled ? find() : null;
      if (target !== null || now - goneAt > DIALOG_GONE_MS) {
        done.abort();
        if (target !== null) focusOn(target);
      }
    }
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
}

/**
 * Focuses `target` if the control that had the focus has gone, as a recovered or relinked
 * item's button does.
 */
export function keepFocusOn(target: RefObject<HTMLElement | null>): void {
  focusIfLost(() => target.current);
}
