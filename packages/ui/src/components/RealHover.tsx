// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { ComponentPropsWithRef } from "react";
import { useRef } from "react";

/** Whether the last input came from no mouse: a key, or a click that a screen reader makes. */
let withoutMouse = false;
/** Where the mouse was last, in the window. */
let last: { readonly x: number; readonly y: number } | null = null;

function onPointer(event: PointerEvent): void {
  const { clientX: x, clientY: y } = event;
  // The browser sends these events too when the page changes under a mouse that rests: they
  // have its old place.
  const moved = last !== null && (last.x !== x || last.y !== y);
  if (moved || event.type === "pointerdown") withoutMouse = false;
  last = { x, y };
}

if (typeof window !== "undefined") {
  // On the window and first, so that React's handlers find the values up to date.
  const options = { capture: true, passive: true };
  for (const type of ["pointermove", "pointerover", "pointerdown"] as const) {
    window.addEventListener(type, onPointer, options);
  }
  window.addEventListener(
    "keydown",
    () => {
      withoutMouse = true;
    },
    options,
  );
  window.addEventListener(
    "click",
    (event) => {
      if (event.detail === 0) withoutMouse = true;
    },
    options,
  );
}

/**
 * The element of a menu item that opens a submenu, for React Aria's `render`: it hears of a
 * mouse only once that has moved. React Aria (3.54.0) opens a submenu 200 ms after the mouse
 * enters its item and gives it the focus, and the browser says "enter" also when a menu opens,
 * or scrolls, under a mouse that rests. A menu opened with a key then lost the focus to the
 * submenu by itself (A11Y-05). For its other items and for lists, React Aria checks that the
 * mouse is in use. The first real move over the item counts as entering it.
 */
export function RealHoverItem({
  onPointerEnter,
  onPointerMove,
  onPointerLeave,
  ...props
}: ComponentPropsWithRef<"div">) {
  /** Whether the mouse is on the item and has not moved since. */
  const rests = useRef(false);
  return (
    <div
      {...props}
      onPointerEnter={(event) => {
        rests.current = withoutMouse;
        if (!rests.current) onPointerEnter?.(event);
      }}
      onPointerMove={(event) => {
        if (rests.current && !withoutMouse) {
          rests.current = false;
          onPointerEnter?.(event);
        }
        onPointerMove?.(event);
      }}
      onPointerLeave={(event) => {
        rests.current = false;
        onPointerLeave?.(event);
      }}
    />
  );
}
