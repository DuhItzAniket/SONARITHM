// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { RefCallback } from "react";
import { setInteractionModality } from "react-aria";

/** The keys that move the focus in a list or a grid and that the browser scrolls with. */
const SCROLL_KEYS: ReadonlySet<string> = new Set([
  "PageUp",
  "PageDown",
  "Home",
  "End",
]);

/**
 * Tells React Aria that the keyboard is in use, if `key` is one of the four. It (3.54.0) does
 * not count a key with Ctrl or Cmd as such, so after a mouse click Ctrl+End moved the focus without
 * scrolling to it and without a focus ring (F-295). Returns whether it is one of them.
 */
export function heedScrollKey(key: string): boolean {
  if (!SCROLL_KEYS.has(key)) return false;
  setInteractionModality("keyboard");
  return true;
}

function onKeyDown(event: KeyboardEvent): void {
  // In a text field, Home and End move the caret.
  const typing =
    event.target instanceof Element &&
    event.target.closest("input, textarea, [contenteditable]") !== null;
  if (!typing && heedScrollKey(event.key)) event.preventDefault();
}

/**
 * The `ref` of every React Aria collection (list, menu, tree, grid): it leaves Page Up, Page
 * Down, Home and End to the collection. React Aria moves the focus and scrolls to it, but up
 * to 3.53.1 it did not stop the browser from scrolling for the same key, as it does for the
 * arrows. The focused item could then be far out of view: Home went to the first item and the
 * browser to the top of the region around the list (F-295; A11Y-05). 3.54.0 stops the browser
 * for a key it has a use for; this stops it for the four keys always.
 */
export const ownScrollKeys: RefCallback<HTMLElement> = (element) => {
  element?.addEventListener("keydown", onKeyDown);
  return () => {
    element?.removeEventListener("keydown", onKeyDown);
  };
};
