// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { RefObject } from "react";
import { useLayoutEffect } from "react";

/**
 * Brings the button of a menu or a list into view as that opens. Put it **before** the
 * `Popover`: effects run in that order, and React Aria measures the button's place in the
 * popover's own. It opens the popover beside the button wherever that is, and stops the page
 * from scrolling. If the page had scrolled away from the focused button, as it can in a small
 * window, the first items were above the window and stayed there (F-297;
 * A11Y-05, WCAG 2.4.7).
 */
export function TriggerInView({
  isOpen,
  trigger,
}: {
  readonly isOpen: boolean;
  readonly trigger: RefObject<HTMLElement | null>;
}) {
  useLayoutEffect(() => {
    if (isOpen) {
      trigger.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  }, [isOpen, trigger]);
  return null;
}
