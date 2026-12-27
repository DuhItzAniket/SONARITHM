// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * Scrolls the regions around `scroller` until the band of it from `top` to `top + height`, in
 * pixels below its own upper edge, is inside each of them. For a row that is not on the page
 * yet, which cannot be scrolled to itself: the table renders only the rows that are inside the
 * window, not all that its own height would show (F-295).
 */
export function revealBand(
  scroller: HTMLElement,
  top: number,
  height: number,
): void {
  for (
    let region = scroller.parentElement;
    region !== null;
    region = region.parentElement
  ) {
    // `hidden` can be scrolled by script too, but not back by the person.
    if (!/auto|scroll/.test(getComputedStyle(region).overflowY)) continue;
    const view = region.getBoundingClientRect();
    const at = scroller.getBoundingClientRect().top + top;
    const over = at - view.top;
    const under = at + height - view.bottom;
    // Where both edges are out, the upper one counts.
    if (over < 0) region.scrollTop += over;
    else if (under > 0) region.scrollTop += Math.min(under, over);
  }
}
