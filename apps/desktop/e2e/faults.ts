// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Page } from "@playwright/test";

/**
 * Focuses every enabled control shown inside `scope`, first to last and then back, and says
 * what is wrong with each: outside what its regions and the window show, under something
 * else, or without a focus ring. The cells of a table have their own test: they are drawn
 * again while the focus moves.
 */
export async function faults(page: Page, scope = "body") {
  // Firefox scrolls to a focused control only when next to nothing of it is in view. No
  // webview of the app is Firefox, so there the test scrolls the rest of the way.
  const helps = page.context().browser()?.browserType().name() === "firefox";
  return page.evaluate(
    async ({ scope, helps }) => {
      const inside = document.querySelector(scope);
      if (inside === null) throw new Error(`nothing matches ${scope}`);
      const controls = [
        ...inside.querySelectorAll<HTMLElement>(
          'button, input, textarea, select, a[href], [role="tab"], [role="textbox"], [role="application"]',
        ),
      ].filter(
        (el) =>
          !el.matches(":disabled") &&
          el.closest(
            '[inert], [hidden], [aria-hidden="true"], [data-announcer]',
          ) === null &&
          el.getClientRects().length > 0,
      );
      /** What the window and every scrolling part around an element leave to be seen. */
      const viewOf = (of: Element) => {
        const view = {
          left: 0,
          top: 0,
          right: innerWidth,
          bottom: innerHeight,
        };
        for (let up = of.parentElement; up !== null; up = up.parentElement) {
          if (
            getComputedStyle(up).overflow === "visible" ||
            up === document.documentElement ||
            up === document.body
          )
            continue;
          const box = up.getBoundingClientRect();
          const left = box.left + up.clientLeft;
          const top = box.top + up.clientTop;
          view.left = Math.max(view.left, left);
          view.top = Math.max(view.top, top);
          view.right = Math.min(view.right, left + up.clientWidth);
          view.bottom = Math.min(view.bottom, top + up.clientHeight);
        }
        return view;
      };
      const found = new Set<string>();
      /** What is wrong with a control that has just been given the focus. */
      const look = (el: HTMLElement) => {
        // A radio button or switch is hidden; its label is what is seen and clicked.
        // So is the input of a slider: its thumb is what is seen.
        const label =
          el instanceof HTMLInputElement ? el.closest("label") : null;
        const thumb = el.matches('[type="range"]')
          ? el.closest('[style*="clip"]')?.parentElement
          : null;
        const shown = label ?? thumb ?? el;
        const name = (
          el.getAttribute("aria-label") ?? shown.textContent
        ).trim();
        const wrong: string[] = [];
        const say = (what: string) =>
          wrong.push(
            `${el.closest("[data-region]")?.getAttribute("data-region") ?? "page"}: ${el.getAttribute("role") ?? el.tagName.toLowerCase()} "${name.slice(0, 40)}" ${what}`,
          );
        if (!el.contains(document.activeElement)) {
          say("does not take the focus");
          return wrong;
        }
        const view = viewOf(shown);
        const box = shown.getBoundingClientRect();
        const tall = box.height > view.bottom - view.top;
        const wide = box.width > view.right - view.left;
        const slack = 0.5;
        // Where a hidden input has the focus, the browser scrolls to that and not to its row.
        // WebKit then leaves a few pixels of the row out; the part with the ring is checked
        // in full below.
        const edge = shown === el ? slack : box.height / 4;
        if (
          (!wide &&
            (box.left < view.left - slack || box.right > view.right + slack)) ||
          (!tall &&
            (box.top < view.top - edge || box.bottom > view.bottom + edge))
        ) {
          say("is cut off");
        }
        // Nine points of it, or of the part that a window this small can show.
        const left = Math.max(box.left, view.left);
        const top = Math.max(box.top, view.top);
        const width = Math.min(box.right, view.right) - left;
        const height = Math.min(box.bottom, view.bottom) - top;
        const hits = [0.2, 0.5, 0.8].flatMap((x) =>
          [0.2, 0.5, 0.8].map((y) =>
            document.elementFromPoint(left + width * x, top + height * y),
          ),
        );
        if (
          width <= 0 ||
          height <= 0 ||
          !hits.every((at) => shown.contains(at))
        ) {
          say("is covered");
        }
        // The ring is on the control, on a part of it such as a switch's track, on the cell
        // that has the focus, or on the editor around the text.
        const ringed = [
          el.closest(".cm-editor"),
          shown,
          ...shown.querySelectorAll("*"),
        ].find((part) => {
          if (part === null) return false;
          const style = getComputedStyle(part);
          return style.outlineStyle !== "none" && style.outlineWidth !== "0px";
        });
        if (ringed === null || ringed === undefined) {
          say("shows no focus");
          return wrong;
        }
        const style = getComputedStyle(ringed);
        const reach =
          Number.parseFloat(style.outlineOffset) +
          Number.parseFloat(style.outlineWidth);
        const ring = ringed.getBoundingClientRect();
        const seen = viewOf(ringed);
        const cut = [
          ring.left - reach < seen.left - slack && "left",
          ring.right + reach > seen.right + slack && "right",
          ring.top - reach < seen.top - slack && "top",
          ring.bottom + reach > seen.bottom + slack && "bottom",
        ].filter((side) => side !== false);
        // The top bar's first row stands at the window's edge, where the ring's upper side has
        // no room. What is higher than its place cannot show both ends, but must show some.
        const atEdge =
          cut.join() === "top" &&
          scrollY === 0 &&
          el.closest('[data-region="top"]') !== null;
        // The editor's ring is around the text that has the focus, so the browser does not
        // scroll to it: three sides are enough there too.
        const around = cut.length === 1 && !shown.contains(ringed);
        const high = ring.height > seen.bottom - seen.top;
        const gone = ring.bottom <= seen.top || ring.top >= seen.bottom;
        if (gone || (cut.length > 0 && !atEdge && !around && !high)) {
          say(`has its ring cut off: ${cut.join(", ")}`);
        }
        return wrong;
      };
      for (const el of [...controls, ...controls.toReversed()]) {
        el.focus();
        // A group of controls first gives the focus to the one that had it last.
        if (!el.contains(document.activeElement)) el.focus();
        if (helps) document.activeElement?.scrollIntoView({ block: "nearest" });
        // A frame for the scrolling, and one for the ring.
        for (let i = 0; i < 2; i++) {
          await new Promise((done) => requestAnimationFrame(done));
        }
        let wrong = look(el);
        if (wrong.length > 0) {
          // WebKit can still be scrolling. What counts is the page once it is still.
          await new Promise((done) => setTimeout(done, 400));
          wrong = look(el);
        }
        for (const each of wrong) found.add(each);
      }
      return { count: controls.length, found: [...found] };
    },
    { scope, helps },
  );
}

/** The regions that are wider than their place, which would need scrolling sideways. */
export const sideways = (page: Page) =>
  page.evaluate(() =>
    [
      document.documentElement,
      ...document.querySelectorAll<HTMLElement>(
        "[data-region], [data-region] > div",
      ),
    ]
      // The chart image of the Points tab is wider by its two borders, a pixel each.
      .filter((el) => el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 2)
      .map(
        (el) =>
          `${el.dataset.region ?? el.tagName} ${String(el.scrollWidth)} in ${String(el.clientWidth)}`,
      ),
  );
