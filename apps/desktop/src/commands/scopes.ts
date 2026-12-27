// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

/**
 * Where a binding applies (keyboard-and-navigation §2). `widget` scopes are named by the
 * focused widget: explorer, table, tree, inspector, editor.
 */
export type Scope =
  | "global"
  | "region"
  | "explorer"
  | "table"
  | "tree"
  | "inspector"
  | "editor"
  | "overlay";

/**
 * The scopes active for the focused element, highest precedence first: overlay, then the
 * focused widget, then the region, then global (§2). A text field keeps its own editing
 * keys: `typing` tells the dispatcher to let character keys through.
 */
export interface ActiveScopes {
  readonly scopes: readonly Scope[];
  readonly typing: boolean;
  /**
   * The focused element is a form control that takes no text (a radio, a checkbox, a
   * range): it keeps its unmodified keys (Space, the arrows), but Primary with an editing
   * letter is the app's, since there is no typing to undo or select (B05-T06).
   */
  readonly control?: boolean;
  /**
   * The overlay is one of the app's dialogs, not a menu or a list: context help (F1) opens
   * over it.
   */
  readonly modal?: boolean;
}

/** Input types that take typed text; every other input type is a control. */
const TEXT_INPUTS = new Set([
  "text",
  "search",
  "email",
  "url",
  "tel",
  "password",
  "number",
  "date",
  "datetime-local",
  "month",
  "time",
  "week",
]);

const WIDGET_SCOPES = new Set<Scope>([
  "explorer",
  "table",
  "tree",
  "inspector",
  "editor",
]);

/** The active scopes for `element` (the focused element, or `null` for the page). */
export function activeScopes(element: Element | null): ActiveScopes {
  const scopes: Scope[] = [];
  const overlay = element?.closest(
    '[role="dialog"], [role="alertdialog"], [role="menu"]',
  );
  if (overlay) {
    scopes.push("overlay");
  }
  const modal = overlay?.matches("[data-modal-dialog]") === true;
  const widget = element?.closest<HTMLElement>("[data-scope]")?.dataset
    .scope as Scope | undefined;
  if (widget !== undefined && WIDGET_SCOPES.has(widget)) {
    scopes.push(widget);
  }
  if (element?.closest("[data-region]")) {
    scopes.push("region");
  }
  scopes.push("global");
  const control =
    element instanceof HTMLInputElement && !TEXT_INPUTS.has(element.type);
  const typing =
    element instanceof HTMLInputElement ||
    element instanceof HTMLTextAreaElement ||
    (element instanceof HTMLElement && element.isContentEditable);
  return { scopes, typing, control, modal };
}
