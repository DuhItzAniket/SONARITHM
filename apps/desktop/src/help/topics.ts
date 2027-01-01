// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Scope } from "../commands/scopes.ts";

/** What help explains: a place in the window (keyboard §5.17). */
export type HelpTopic =
  | "app"
  | "top"
  | "transport"
  | "project"
  | "workspace"
  | "explorer"
  | "braille"
  | "plot"
  | "table"
  | "points"
  | "spec"
  | "inspector"
  | "function"
  | "splitter"
  | "status"
  | "announcements"
  | "diagnostics"
  | "checks"
  | "streams"
  | "tutorial"
  | "dialog"
  | "palette";

/** A key the place's own control has, which no command names: the key and what it does. */
export interface HelpKey {
  /** The Fluent message for the key; `$primary` is Ctrl or Cmd (KB-07). */
  readonly key: string;
  /** The Fluent message for what it does. */
  readonly does: string;
}

/** The help of one topic, besides its name and text (`ui-help-<topic>`, `-about`). */
export interface HelpContent {
  readonly keys?: readonly HelpKey[];
  /** All commands of this scope, as Shift+F1 lists them. */
  readonly scope?: Scope;
  /** Commands of a wider scope that belong here. */
  readonly commands?: readonly string[];
  /** Whether to say how a screen reader lets the explorer have its keys (keyboard §2). */
  readonly mode?: "first" | "last";
}

const GRID_KEYS: readonly HelpKey[] = [
  { key: "ui-help-key-arrows", does: "ui-help-grid-arrows" },
  { key: "ui-help-key-home-end", does: "ui-help-grid-home-end" },
  { key: "ui-help-key-page", does: "ui-help-grid-page" },
  { key: "ui-help-key-primary-home-end", does: "ui-help-grid-ends" },
];
const SORT_KEY: HelpKey = {
  key: "ui-help-key-enter-header",
  does: "ui-help-grid-sort",
};
const TOOLBAR_KEY: HelpKey = {
  key: "ui-help-key-left-right",
  does: "ui-help-toolbar",
};
const TAB_KEY: HelpKey = {
  key: "ui-help-key-left-right",
  does: "ui-help-tabs",
};

/** The help of every topic. The keys follow keyboard §5; change both together. */
export const HELP: Readonly<Record<HelpTopic, HelpContent>> = {
  app: {
    commands: [
      "app.palette",
      "view.nextRegion",
      "view.prevRegion",
      "view.focusExplorer",
      "transport.playPause",
      "transport.stopAll",
    ],
    mode: "last",
  },
  top: {
    commands: [
      "file.new",
      "file.open",
      "file.openRecent",
      "data.quickSpec",
      "file.save",
      "file.saveAs",
      "file.export",
    ],
  },
  transport: {
    keys: [TOOLBAR_KEY],
    commands: [
      "transport.playPause",
      "transport.stopAll",
      "transport.level",
      "transport.louder",
      "transport.softer",
      "transport.back",
      "transport.forward",
      "transport.goToTime",
      "transport.loop",
      "transport.faster",
      "transport.slower",
      "transport.normalSpeed",
    ],
  },
  project: {
    commands: [
      "file.open",
      "file.openRecent",
      "file.save",
      "data.newFunction",
      "data.quickSpec",
      "data.relink",
    ],
  },
  workspace: {
    keys: [TAB_KEY],
    commands: ["view.focusExplorer", "spec.edit", "view.points"],
    mode: "last",
  },
  explorer: { scope: "explorer", mode: "first" },
  braille: {
    keys: [
      { key: "ui-help-key-braille-review", does: "ui-help-braille-review" },
      { key: "ui-help-key-enter", does: "ui-help-braille-enter" },
    ],
  },
  plot: {
    keys: [TOOLBAR_KEY],
    commands: [
      "view.focusExplorer",
      "view.zoomIn",
      "view.zoomOut",
      "view.zoomReset",
      "view.panLeft",
      "view.panRight",
    ],
    mode: "last",
  },
  table: {
    keys: [...GRID_KEYS, SORT_KEY],
    scope: "table",
  },
  points: {
    keys: [...GRID_KEYS, SORT_KEY],
    commands: ["points.nextLowestConfidence"],
  },
  spec: {
    keys: [{ key: "ui-help-key-tab", does: "ui-help-spec-tab" }],
    scope: "editor",
  },
  inspector: {
    keys: [
      { key: "ui-help-key-section", does: "ui-help-inspector-section" },
      { key: "ui-help-key-up-down", does: "ui-help-inspector-step" },
      { key: "ui-help-key-page", does: "ui-help-inspector-page" },
    ],
    commands: ["edit.undo", "edit.redo"],
  },
  function: { commands: ["data.newFunction"] },
  splitter: {
    keys: [
      { key: "ui-help-key-left-right", does: "ui-help-splitter-width" },
      { key: "ui-help-key-home-end", does: "ui-help-splitter-ends" },
      { key: "ui-help-key-enter", does: "ui-help-splitter-enter" },
    ],
    commands: ["view.toggleRegion"],
  },
  status: {
    keys: [TAB_KEY],
    commands: ["view.announcements", "output.send", "output.stop"],
  },
  announcements: { commands: ["view.announcements", "nav.repeat"] },
  diagnostics: {
    keys: [
      { key: "ui-help-key-up-down", does: "ui-help-list-move" },
      { key: "ui-help-key-enter", does: "ui-help-diagnostics-enter" },
    ],
  },
  checks: {
    keys: [
      { key: "ui-help-key-up-down", does: "ui-help-list-move" },
      { key: "ui-help-key-enter", does: "ui-help-diagnostics-enter" },
      { key: "ui-help-key-right", does: "ui-help-checks-buttons" },
      { key: "ui-help-key-left", does: "ui-help-checks-to-row" },
    ],
    commands: ["view.checks"],
  },
  streams: {
    commands: ["stream.connect", "stream.listen", "stream.setUp"],
  },
  tutorial: {
    commands: [
      "tutorial.sayStep",
      "tutorial.show",
      "tutorial.continue",
      "tutorial.start",
      "transport.playPause",
      "transport.stopAll",
      "transport.louder",
      "transport.softer",
    ],
  },
  dialog: {
    keys: [
      { key: "ui-help-key-tab", does: "ui-help-dialog-tab" },
      { key: "ui-help-key-escape", does: "ui-help-dialog-escape" },
    ],
  },
  palette: {
    keys: [
      { key: "ui-help-key-up-down", does: "ui-help-list-move" },
      { key: "ui-help-key-enter", does: "ui-help-palette-enter" },
      { key: "ui-help-key-escape", does: "ui-help-palette-escape" },
    ],
  },
};

/** Whether a command of `scope` can be run by its key in a place whose own scope is `own`. */
export function worksAt(scope: Scope, own: Scope | undefined): boolean {
  return scope === "global" || scope === "region" || scope === own;
}

function isTopic(name: string | undefined): name is HelpTopic {
  return name !== undefined && Object.hasOwn(HELP, name);
}

/**
 * The topic of `element` (the focused element, or `null` for the page): the nearest
 * `data-help` around it, else a dialog's general help, else its region, which has the name
 * of a topic (keyboard §3). A dialog is outside every region, whatever opened it.
 */
export function helpTopic(element: Element | null): HelpTopic {
  const place = element?.closest<HTMLElement>(
    "[data-help], [data-modal-dialog], [data-region]",
  )?.dataset;
  if (isTopic(place?.help)) return place.help;
  if (place?.modalDialog !== undefined) return "dialog";
  return isTopic(place?.region) ? place.region : "app";
}
