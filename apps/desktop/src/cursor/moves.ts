// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { CursorState } from "@sonarithm/ipc";

/** A move of the shared cursor that a view sent (`cursor_set`). */
export interface OwnMove {
  readonly row: number;
  /** The `seq` the app core gave it; `null` until it answers. */
  readonly seq: number | null;
}

/**
 * The row the shared cursor is on, as the view that sent `own` should take it (F-246): its
 * own move until the app core has reported that move or a later one, then the report. So a
 * report that is on its way never makes a view act on the row before, and a move from
 * elsewhere is never missed because the view remembers only its own.
 */
export function cursorRow(
  cursor: CursorState | null,
  dataset: string,
  own: OwnMove | null,
): number | null {
  if (
    own !== null &&
    (own.seq === null || cursor === null || cursor.seq < own.seq)
  ) {
    return own.row;
  }
  return cursor?.dataset === dataset ? cursor.row : null;
}

/** A dialog the focus can go to and come back from. */
const DIALOG = '[role="dialog"], [role="alertdialog"]';

/** Whether `target` is in a dialog. */
export function inDialog(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest(DIALOG) !== null;
}

/**
 * Tells a dialog (the palette, a confirmation) giving the focus back to the row it took it
 * from, apart from the person moving to that row (F-246). Such a return never moves the
 * shared cursor: "Next at this level" run twice from the palette goes two points on, not
 * back to the focused row in between.
 */
export class FocusReturn {
  private row: string | number | null = null;
  private taken = false;

  /** The focus left the row for `to`. */
  left(to: EventTarget | null): void {
    this.taken = inDialog(to);
  }

  /** The focus came to `row` (its number or its ID); returns whether a dialog gave it back. */
  came(row: string | number): boolean {
    const back = this.taken && this.row === row;
    this.taken = false;
    this.row = row;
    return back;
  }
}
