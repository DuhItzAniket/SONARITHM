// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * Keeps the control that has the focus in view when the window or the text changes size
 * (F-248; A11Y-05, WCAG 2.4.7, 2.4.11). What is above it grows, or its region gets lower, and
 * the browser leaves every scroll position as it is.
 *
 * It only puts back what the change took away. A control that was out of view before, because
 * the person had scrolled away from it, stays there, and one that is still in view is not moved.
 */

/** How much of the control can be seen. */
type Sight = "whole" | "part" | "none";

/** A pixel lost to rounding is not a part that is out of view. */
const SLACK_PX = 1;
const WHOLE = 0.99;

/**
 * For how many frames a change is followed. The layout takes some to come to rest: the frame
 * chooses it, and the tables measure their rows after that.
 */
const FRAMES = 20;

/**
 * What a person sees as the focused control: the label of a hidden switch or radio input, the
 * thumb of a slider, and in an editor the line with the caret, since the text is higher than
 * its region.
 */
function shownOf(active: Element): Element {
  if (active instanceof HTMLInputElement) {
    return (
      active.closest("label") ??
      active.closest('[style*="clip"]')?.parentElement ??
      active
    );
  }
  if (active instanceof HTMLElement && active.isContentEditable) {
    const node = document.getSelection()?.focusNode ?? null;
    const at = node instanceof Element ? node : node?.parentElement;
    const line = at?.closest(".cm-line");
    if (line !== null && line !== undefined && active.contains(line)) {
      return line;
    }
  }
  return active;
}

/** How much of `shown` the window and every scrolling region around it leave in view. */
function sightOf(shown: Element): Sight {
  const at = shown.getBoundingClientRect();
  const view = { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
  for (
    let region = shown.parentElement;
    region !== null && region !== document.documentElement;
    region = region.parentElement
  ) {
    if (getComputedStyle(region).overflowY === "visible") continue;
    const box = region.getBoundingClientRect();
    view.left = Math.max(view.left, box.left);
    view.top = Math.max(view.top, box.top);
    view.right = Math.min(view.right, box.right);
    view.bottom = Math.min(view.bottom, box.bottom);
  }
  if (
    at.right <= view.left ||
    at.left >= view.right ||
    at.bottom <= view.top ||
    at.top >= view.bottom
  ) {
    return "none";
  }
  // Under a heading that stays in view, a row is out of it: the row keeps room for that.
  const above = Number.parseFloat(getComputedStyle(shown).scrollMarginTop) || 0;
  return at.left >= view.left - SLACK_PX &&
    at.top - above >= view.top - SLACK_PX &&
    at.right <= view.right + SLACK_PX &&
    at.bottom <= view.bottom + SLACK_PX
    ? "whole"
    : "part";
}

/** What a person does to scroll; a press or a key can also be what gave the focus. */
const SCROLLS: ReadonlySet<string> = new Set(["wheel", "touchmove"]);

/** Where the regions around the control are scrolled to, and what their sizes are. */
interface Place {
  readonly region: Element;
  readonly scrolled: string;
  readonly size: string;
}

function placesOf(shown: Element): readonly Place[] {
  const places: Place[] = [];
  for (
    let region = shown.parentElement;
    region !== null;
    region = region.parentElement
  ) {
    // The editor corrects its own scrolling once it has measured its lines.
    if (region.closest(".cm-editor") !== null) continue;
    places.push({
      region,
      scrolled: [region.scrollLeft, region.scrollTop].join(),
      size: [
        region.scrollWidth,
        region.scrollHeight,
        region.clientWidth,
        region.clientHeight,
      ].join(),
    });
  }
  return places;
}

/**
 * Whether something else has scrolled since `then`: a layout that comes to rest changes sizes
 * with the positions, so a position that changes alone was changed on purpose.
 */
function scrolledSince(then: readonly Place[], now: readonly Place[]): boolean {
  return (
    then.length === now.length &&
    then.every(
      ({ region, size }, i) =>
        region === now[i]?.region && size === now[i].size,
    ) &&
    then.some(({ scrolled }, i) => scrolled !== now[i]?.scrolled)
  );
}

export interface FocusWatch {
  /** Call it when the window or the text has changed size. */
  readonly changed: () => void;
  readonly stop: () => void;
}

/** Watches what has the focus, so that {@link FocusWatch.changed} knows what was in view. */
export function watchFocus(): FocusWatch {
  let shown: Element | null = null;
  /**
   * How `shown` was seen before a change; while one is followed, before that one. "new" has
   * just got the focus, and the observer has not told yet that it is in view: it needs a
   * frame, which takes long on a slow machine or in a long dialog. The browser brings such a
   * control into view, but a frame can fall between the focus and that scroll. The observer
   * then says that the control is out of view, and that is out of date at once (F-353).
   */
  let before: Sight | "new" = "none";
  let framesLeft = 0;
  let frame = 0;
  /** The regions as the last followed frame left them. */
  let left: readonly Place[] = [];

  // Told in the frame after a layout, so at a change it still knows the layout before it.
  const observer = new IntersectionObserver(
    (entries) => {
      const last = entries.at(-1);
      if (last?.target !== shown || framesLeft > 0) return;
      if (before === "new" && last.intersectionRatio < WHOLE) return;
      if (last.intersectionRatio >= WHOLE) before = "whole";
      else before = last.isIntersecting ? "part" : "none";
    },
    { threshold: [0, WHOLE] },
  );

  const target = () => {
    const active = document.activeElement;
    const next =
      active === null || active === document.body ? null : shownOf(active);
    if (next === shown) return;
    observer.disconnect();
    shown = next;
    if (shown === null) return;
    // The app moves the focus itself as a layout changes; it is to be seen then.
    if (framesLeft === 0) before = "new";
    observer.observe(shown);
  };

  const rest = () => {
    if (framesLeft === 0) return;
    framesLeft = 0;
    cancelAnimationFrame(frame);
    if (shown === null) return;
    // Observing it again asks how it is seen now.
    observer.unobserve(shown);
    observer.observe(shown);
  };

  const follow = () => {
    const same = shown;
    target();
    if (shown?.isConnected === true) {
      // By a tool that scrolls without a wheel or a key, such as voice control.
      if (shown === same && scrolledSince(left, placesOf(shown))) {
        rest();
        return;
      }
      const now = sightOf(shown);
      if (before === "whole" ? now !== "whole" : now === "none") {
        shown.scrollIntoView({ block: "nearest", inline: "nearest" });
      }
      left = placesOf(shown);
    }
    if (framesLeft > 1) {
      framesLeft -= 1;
      frame = requestAnimationFrame(follow);
    } else {
      rest();
    }
  };

  // The person goes on by themselves: from here on nothing is moved. With Ctrl or Cmd, the
  // wheel and the keys are the browser's zoom, which is such a change itself.
  const onIntent = (event: Event) => {
    const zooms =
      (event instanceof WheelEvent || event instanceof KeyboardEvent) &&
      (event.ctrlKey || event.metaKey);
    if (zooms) return;
    rest();
    // Scrolled before the observer could tell: perhaps away from it.
    if (before === "new" && SCROLLS.has(event.type)) before = "none";
  };

  const intents = ["wheel", "touchmove", "pointerdown", "keydown"] as const;
  document.addEventListener("focusin", target);
  document.addEventListener("selectionchange", target);
  for (const type of intents) {
    document.addEventListener(type, onIntent, { capture: true, passive: true });
  }
  target();

  return {
    changed: () => {
      if (framesLeft === 0 && (shown === null || before === "none")) return;
      if (before === "new") before = "whole";
      if (framesLeft === 0) left = [];
      framesLeft = FRAMES;
      cancelAnimationFrame(frame);
      // At once, in the frame of the change: waiting for the next one shows a frame without the
      // control, and a long dialog took WebKit half a second for one on a slow machine (F-353).
      follow();
    },
    stop: () => {
      framesLeft = 0;
      cancelAnimationFrame(frame);
      observer.disconnect();
      document.removeEventListener("focusin", target);
      document.removeEventListener("selectionchange", target);
      for (const type of intents) {
        document.removeEventListener(type, onIntent, { capture: true });
      }
    },
  };
}
