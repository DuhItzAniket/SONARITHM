// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { RefCallback } from "react";

const indexOf = (row: Element) => Number(row.getAttribute("aria-rowindex"));

/**
 * Tells assistive technology the order of the rows in `body` (`aria-owns`) while they are out of
 * order in the page, and nothing while they are not.
 */
function tellOrder(body: Element): void {
  const rows = [...body.querySelectorAll('[role="row"][id]')];
  const inOrder = rows.every((row, i) => {
    const before = rows[i - 1];
    return before === undefined || indexOf(before) < indexOf(row);
  });
  if (inOrder) {
    body.removeAttribute("aria-owns");
    return;
  }
  const owns = rows
    .toSorted((a, b) => indexOf(a) - indexOf(b))
    .map((row) => row.id)
    .join(" ");
  if (body.getAttribute("aria-owns") !== owns) {
    body.setAttribute("aria-owns", owns);
  }
}

/**
 * The `ref` of a virtual grid: a screen reader gets its rows in their order also while it
 * scrolls. React Aria draws only the visible rows. As it scrolls, it gives the elements of the
 * rows that have gone to those that come, and puts them in order 300 ms after the last scroll
 * (`Virtualizer`, react-stately 3.52.0). In Chromium a row's number is never less than that of
 * the row before it in the page, whatever its `aria-rowindex` says, so after a jump row 13 was
 * called "row 28" (F-309).
 */
export const keepRowOrder: RefCallback<HTMLElement> = (grid) => {
  if (grid === null) return undefined;
  const tell = () => {
    for (const body of grid.querySelectorAll('[role="rowgroup"]')) {
      tellOrder(body);
    }
  };
  // After React has changed the rows and before the browser tells the change.
  const observer = new MutationObserver(tell);
  observer.observe(grid, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["aria-rowindex"],
  });
  tell();
  return () => {
    observer.disconnect();
  };
};
