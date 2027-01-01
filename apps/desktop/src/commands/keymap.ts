// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Chord, Platform } from "./chords.ts";
import type { Scope } from "./scopes.ts";

/** A command of the v0 keymap: a stable ID, a name, a scope and default bindings. */
export interface CommandSpec {
  /** Stable; what users remap (keyboard §13 rule 1). */
  readonly id: string;
  /** The Fluent message that names it, with a verb (design-language §12). */
  readonly name: string;
  readonly scope: Scope;
  /** Default bindings on Windows and Linux. */
  readonly keys: readonly Chord[];
  /** Default bindings on macOS, where they differ (Cmd for Ctrl, KB-07). */
  readonly macKeys?: readonly Chord[];
}

/**
 * The global and region commands of the v0 keymap (keyboard-and-navigation §5.1, §5.2).
 * Commands appear in the palette once their feature registers a handler; the bindings
 * here are checked by the keymap lint either way. The table, tree, inspector and editor
 * keymaps join with their widgets (B04, B05).
 *
 * The chart explorer's keymap v0 (B03-T09; keyboard-and-navigation §4.2, §5.4, §5.5) is
 * scoped to the explorer: its single keys work only there (KB-02, WCAG 2.1.4), Jump is Ctrl
 * on Windows and Linux and Option on macOS, and no binding takes a screen reader's keys
 * (§12: never Insert, CapsLock, the numpad or Ctrl+Option). Compare (C), selection
 * (Shift+arrows), the legend (L) and zoom to the node (Z, Shift+Z) join
 * with their features; A, J, K, M, O and U stay free and E reserved. The modality and
 * verbosity toggles (T, S, B, V, Shift+T) flip the effective value in the app core
 * (`modality_toggle`), which saves and announces it. Shift+B switches the braille line
 * between the review line and the sparkline, a device setting (`settings.braille.mode`).
 */
export const DEFAULT_KEYMAP: readonly CommandSpec[] = [
  {
    id: "app.palette",
    name: "command-app-palette",
    scope: "global",
    keys: ["Ctrl+Shift+P", "Ctrl+K"],
    macKeys: ["Shift+Meta+P", "Meta+K"],
  },
  {
    id: "file.new",
    name: "command-file-new",
    scope: "global",
    keys: ["Ctrl+N"],
    macKeys: ["Meta+N"],
  },
  {
    id: "file.open",
    name: "command-file-open",
    scope: "global",
    keys: ["Ctrl+O"],
    macKeys: ["Meta+O"],
  },
  {
    // B05-T09: from the File menu and the palette.
    id: "file.openRecent",
    name: "command-file-open-recent",
    scope: "global",
    keys: [],
  },
  {
    id: "file.save",
    name: "command-file-save",
    scope: "global",
    keys: ["Ctrl+S"],
    macKeys: ["Meta+S"],
  },
  {
    id: "file.saveAs",
    name: "command-file-save-as",
    scope: "global",
    keys: ["Ctrl+Shift+S"],
    macKeys: ["Shift+Meta+S"],
  },
  {
    id: "file.export",
    name: "command-file-export",
    scope: "global",
    keys: ["Ctrl+E"],
    macKeys: ["Meta+E"],
  },
  {
    // C03-T08b: from the palette; a default key waits for the keymap review.
    id: "data.newFunction",
    name: "command-data-new-function",
    scope: "global",
    keys: [],
  },
  {
    // From the File menu, the empty Spec tab, the Inspector and the palette; a default key
    // waits for the keymap review.
    id: "data.quickSpec",
    name: "command-data-quick-spec",
    scope: "global",
    keys: [],
  },
  {
    // B05-T09: from the Project region and the palette (ADR-0017).
    id: "data.relink",
    name: "command-data-relink",
    scope: "global",
    keys: [],
  },
  {
    id: "edit.undo",
    name: "command-edit-undo",
    scope: "global",
    keys: ["Ctrl+Z"],
    macKeys: ["Meta+Z"],
  },
  {
    id: "edit.redo",
    name: "command-edit-redo",
    scope: "global",
    keys: ["Ctrl+Y", "Ctrl+Shift+Z"],
    macKeys: ["Shift+Meta+Z"],
  },
  {
    id: "edit.find",
    name: "command-edit-find",
    scope: "global",
    keys: ["Ctrl+F"],
    macKeys: ["Meta+F"],
  },
  {
    // C02-T10, keyboard §5.11: unbound by default; reached from the palette.
    id: "chart.openImage",
    name: "command-chart-open-image",
    scope: "global",
    keys: [],
  },
  {
    // C02-T11, keyboard §5.12: the Points tab; unbound by default.
    id: "view.points",
    name: "command-view-points",
    scope: "global",
    keys: [],
  },
  {
    // C02-T11, keyboard §5.12: the next point in a series' lowest-confidence stretch, the
    // stretch announcements name (C02-T09, OD-07); unbound by default.
    id: "points.nextLowestConfidence",
    name: "command-points-next-lowest",
    scope: "global",
    keys: [],
  },
  {
    id: "app.preferences",
    name: "command-app-preferences",
    scope: "global",
    keys: ["Ctrl+Comma"],
    macKeys: ["Meta+Comma"],
  },
  {
    // B05-T10: from the palette and from Preferences.
    id: "app.profiles",
    name: "command-app-profiles",
    scope: "global",
    keys: [],
  },
  {
    // KB-09, keyboard §5.17: also in a dialog. The explorer has its own command for F1.
    id: "help.context",
    name: "command-help-context",
    scope: "global",
    keys: ["F1"],
  },
  {
    id: "help.keyboard",
    name: "command-help-keyboard",
    scope: "global",
    keys: ["Shift+F1"],
  },
  {
    id: "view.zoomIn",
    name: "command-view-zoom-in",
    scope: "global",
    keys: ["Ctrl+Plus"],
    macKeys: ["Meta+Plus"],
  },
  {
    id: "view.zoomOut",
    name: "command-view-zoom-out",
    scope: "global",
    keys: ["Ctrl+Minus"],
    macKeys: ["Meta+Minus"],
  },
  {
    id: "view.zoomReset",
    name: "command-view-zoom-reset",
    scope: "global",
    keys: ["Ctrl+0"],
    macKeys: ["Meta+0"],
  },
  {
    id: "view.focusExplorer",
    name: "command-view-focus-explorer",
    scope: "global",
    keys: ["Ctrl+Shift+C"],
    macKeys: ["Shift+Meta+C"],
  },
  {
    id: "view.announcements",
    name: "command-view-announcements",
    scope: "global",
    keys: ["Ctrl+Shift+H"],
    macKeys: ["Shift+Meta+H"],
  },
  {
    id: "view.checks",
    name: "command-view-checks",
    scope: "global",
    keys: [],
  },
  {
    id: "transport.playPause",
    name: "command-transport-play-pause",
    scope: "global",
    keys: ["Ctrl+Shift+Space"],
    macKeys: ["Shift+Meta+Space"],
  },
  {
    // Keyboard §5.3: Escape in the explorer, after closing an overlay; the toolbar's Stop
    // button and stop-all audio (Ctrl+Period) always work too.
    id: "transport.stop",
    name: "command-transport-stop",
    scope: "explorer",
    keys: ["Escape"],
  },
  {
    // Keyboard §5.3: unbound by default; reached from the toolbar and the palette.
    id: "transport.loop",
    name: "command-transport-loop",
    scope: "global",
    keys: [],
  },
  {
    // B06-T06: scrubbing without a drag (A11Y-26), unbound by default like Loop; reached
    // from the toolbar and the palette.
    id: "transport.back",
    name: "command-transport-back",
    scope: "global",
    keys: [],
  },
  {
    id: "transport.forward",
    name: "command-transport-forward",
    scope: "global",
    keys: [],
  },
  {
    id: "transport.goToTime",
    name: "command-transport-go-to-time",
    scope: "global",
    keys: [],
  },
  {
    // Keyboard §5.3 (FR-050): the playback speed, one step at a time.
    id: "transport.faster",
    name: "command-transport-faster",
    scope: "explorer",
    keys: ["Shift+ArrowUp"],
  },
  {
    id: "transport.slower",
    name: "command-transport-slower",
    scope: "explorer",
    keys: ["Shift+ArrowDown"],
  },
  {
    id: "transport.normalSpeed",
    name: "command-transport-normal-speed",
    scope: "global",
    keys: [],
  },
  {
    id: "transport.stopAll",
    name: "command-transport-stop-all",
    scope: "global",
    keys: ["Ctrl+Period"],
    macKeys: ["Meta+Period"],
  },
  {
    // Keyboard §5.3 (F-239): from the palette; a default key waits for the keymap review.
    id: "transport.level",
    name: "command-transport-level",
    scope: "global",
    keys: [],
  },
  {
    // B07-T01 (HS-06): 2 dB a step; default keys wait for the B07 key matrix.
    id: "transport.louder",
    name: "command-transport-louder",
    scope: "global",
    keys: [],
  },
  {
    id: "transport.softer",
    name: "command-transport-softer",
    scope: "global",
    keys: [],
  },
  {
    // B07-T01: the tutorial, from the Project region, its tab and the palette.
    id: "tutorial.start",
    name: "command-tutorial-start",
    scope: "global",
    keys: [],
  },
  {
    id: "tutorial.continue",
    name: "command-tutorial-continue",
    scope: "global",
    keys: [],
  },
  {
    id: "tutorial.show",
    name: "command-tutorial-show",
    scope: "global",
    keys: [],
  },
  {
    id: "tutorial.sayStep",
    name: "command-tutorial-say-step",
    scope: "global",
    keys: [],
  },
  {
    id: "view.nextRegion",
    name: "command-view-next-region",
    scope: "global",
    keys: ["F6"],
  },
  {
    id: "view.prevRegion",
    name: "command-view-prev-region",
    scope: "global",
    keys: ["Shift+F6"],
  },
  {
    id: "view.menuBar",
    name: "command-view-menu-bar",
    scope: "global",
    keys: ["F10"],
    macKeys: [],
  },
  {
    id: "view.contextMenu",
    name: "command-view-context-menu",
    scope: "global",
    keys: ["Shift+F10"],
  },
  {
    id: "view.toggleRegion",
    name: "command-view-toggle-region",
    scope: "region",
    keys: ["Ctrl+Shift+Backslash"],
    macKeys: ["Shift+Meta+Backslash"],
  },
  {
    id: "nav.next",
    name: "command-nav-next",
    scope: "explorer",
    keys: ["ArrowRight"],
  },
  {
    id: "nav.previous",
    name: "command-nav-previous",
    scope: "explorer",
    keys: ["ArrowLeft"],
  },
  {
    id: "nav.jumpForward",
    name: "command-nav-jump-forward",
    scope: "explorer",
    keys: ["Ctrl+ArrowRight"],
    macKeys: ["Alt+ArrowRight"],
  },
  {
    id: "nav.jumpBack",
    name: "command-nav-jump-back",
    scope: "explorer",
    keys: ["Ctrl+ArrowLeft"],
    macKeys: ["Alt+ArrowLeft"],
  },
  {
    id: "nav.first",
    name: "command-nav-first",
    scope: "explorer",
    keys: ["Home"],
  },
  {
    id: "nav.last",
    name: "command-nav-last",
    scope: "explorer",
    keys: ["End"],
  },
  {
    id: "nav.into",
    name: "command-nav-into",
    scope: "explorer",
    keys: ["ArrowDown"],
  },
  {
    id: "nav.activate",
    name: "command-nav-activate",
    scope: "explorer",
    keys: ["Enter"],
  },
  {
    id: "nav.out",
    name: "command-nav-out",
    scope: "explorer",
    keys: ["ArrowUp", "Backspace"],
  },
  {
    id: "nav.nextSeries",
    name: "command-nav-next-series",
    scope: "explorer",
    keys: ["PageDown"],
  },
  {
    id: "nav.previousSeries",
    name: "command-nav-previous-series",
    scope: "explorer",
    keys: ["PageUp"],
  },
  {
    id: "nav.maximum",
    name: "command-nav-maximum",
    scope: "explorer",
    keys: ["Ctrl+ArrowUp"],
    macKeys: ["Alt+ArrowUp"],
  },
  {
    id: "nav.minimum",
    name: "command-nav-minimum",
    scope: "explorer",
    keys: ["Ctrl+ArrowDown"],
    macKeys: ["Alt+ArrowDown"],
  },
  {
    id: "nav.nextInsight",
    name: "command-nav-next-insight",
    scope: "explorer",
    keys: ["N"],
  },
  {
    id: "nav.previousInsight",
    name: "command-nav-previous-insight",
    scope: "explorer",
    keys: ["Shift+N"],
  },
  {
    id: "nav.xAxis",
    name: "command-nav-x-axis",
    scope: "explorer",
    keys: ["X"],
  },
  {
    id: "nav.yAxis",
    name: "command-nav-y-axis",
    scope: "explorer",
    keys: ["Y"],
  },
  {
    id: "nav.insights",
    name: "command-nav-insights",
    scope: "explorer",
    keys: ["I"],
  },
  {
    id: "nav.filters",
    name: "command-nav-filters",
    scope: "explorer",
    keys: ["F"],
  },
  {
    id: "nav.dataset",
    name: "command-nav-dataset",
    scope: "explorer",
    keys: ["D"],
  },
  {
    id: "nav.goTo",
    name: "command-nav-go-to",
    scope: "explorer",
    keys: ["G"],
  },
  {
    id: "nav.findValue",
    name: "command-nav-find-value",
    scope: "explorer",
    keys: ["Ctrl+F"],
    macKeys: ["Meta+F"],
  },
  {
    id: "nav.whereAmI",
    name: "command-nav-where-am-i",
    scope: "explorer",
    keys: ["W"],
  },
  {
    // SDR-15: P again flips back. The profile keeps it, so undo does not reach it.
    id: "map.flipPolarity",
    name: "command-map-flip-polarity",
    scope: "explorer",
    keys: ["P"],
  },
  {
    id: "nav.repeat",
    name: "command-nav-repeat",
    scope: "explorer",
    keys: ["R"],
  },
  {
    id: "query.menu",
    name: "command-query-menu",
    scope: "explorer",
    keys: ["Q"],
  },
  {
    id: "help.explorer",
    name: "command-help-explorer",
    scope: "explorer",
    keys: ["H", "F1"],
  },
  {
    id: "mod.speech",
    name: "command-mod-speech",
    scope: "explorer",
    keys: ["T"],
  },
  {
    id: "mod.verbosity",
    name: "command-mod-verbosity",
    scope: "explorer",
    keys: ["Shift+T"],
  },
  {
    id: "mod.sonification",
    name: "command-mod-sonification",
    scope: "explorer",
    keys: ["S"],
  },
  {
    id: "mod.braille",
    name: "command-mod-braille",
    scope: "explorer",
    keys: ["B"],
  },
  {
    // Keyboard §5.5 (B03-T10): the braille line's review line or sparkline.
    id: "mod.brailleMode",
    name: "command-mod-braille-mode",
    scope: "explorer",
    keys: ["Shift+B"],
  },
  {
    id: "mod.visual",
    name: "command-mod-visual",
    scope: "explorer",
    keys: ["V"],
  },
  {
    // B06-T06: unbound by default; reached from the palette.
    id: "stream.connect",
    name: "command-stream-connect",
    scope: "global",
    keys: [],
  },
  {
    // "Listen live": starts or ends listening to a stream; palette and Streams tab.
    id: "stream.listen",
    name: "command-stream-listen",
    scope: "global",
    keys: [],
  },
  {
    id: "stream.setUp",
    name: "command-stream-set-up",
    scope: "global",
    keys: [],
  },
  {
    // C04-T09: the dialog that sends the notes to other programs, and the end of it.
    id: "output.send",
    name: "command-output-send",
    scope: "global",
    keys: [],
  },
  {
    id: "output.stop",
    name: "command-output-stop",
    scope: "global",
    keys: [],
  },
  {
    id: "mod.reset",
    name: "command-mod-reset",
    scope: "global",
    keys: [],
  },
  {
    // B04-T07 (A11Y-26): the alternative to dragging the plot sideways; palette and toolbar.
    id: "view.panLeft",
    name: "command-view-pan-left",
    scope: "global",
    keys: [],
  },
  {
    id: "view.panRight",
    name: "command-view-pan-right",
    scope: "global",
    keys: [],
  },
  {
    // Keyboard §5.6 (B04-T05): from the palette while a data table is open.
    id: "table.goToRow",
    name: "command-table-go-to-row",
    scope: "table",
    keys: [],
  },
  {
    // Keyboard §5.18: Primary+F in the Table tab, before the global "Find in this region".
    id: "table.find",
    name: "command-table-find",
    scope: "table",
    keys: ["Ctrl+F"],
    macKeys: ["Meta+F"],
  },
  {
    // As the spec editor's search has it; Cmd+G is macOS's own key for it.
    id: "table.findNext",
    name: "command-table-find-next",
    scope: "table",
    keys: ["F3"],
    macKeys: ["F3", "Meta+G"],
  },
  {
    id: "table.findPrevious",
    name: "command-table-find-previous",
    scope: "table",
    keys: ["Shift+F3"],
    macKeys: ["Shift+F3", "Shift+Meta+G"],
  },
  // The spec editor (B05-T03; keyboard-and-navigation §5.9). CodeMirror keeps its editing,
  // selection, search-panel and text-undo keys; these are the app's, so the palette lists
  // them and users can remap them. Completion is Primary+I, never Ctrl+Space (KB-04).
  {
    id: "spec.edit",
    name: "command-spec-edit",
    scope: "global",
    keys: [],
  },
  // The mode switch (B05-T06; SDR-36): one undoable spec edit each, said by the app core
  // with E-MODE. Unbound; the palette and the Inspector's Mode section reach them.
  {
    id: "spec.modeAnalysis",
    name: "command-spec-mode-analysis",
    scope: "global",
    keys: [],
  },
  {
    id: "spec.modePresentation",
    name: "command-spec-mode-presentation",
    scope: "global",
    keys: [],
  },
  {
    id: "spec.modeMonitoring",
    name: "command-spec-mode-monitoring",
    scope: "global",
    keys: [],
  },
  {
    id: "spec.apply",
    name: "command-spec-apply",
    scope: "editor",
    keys: ["Ctrl+Enter"],
    macKeys: ["Meta+Enter"],
  },
  {
    id: "spec.nextDiagnostic",
    name: "command-spec-next-diagnostic",
    scope: "editor",
    keys: ["F8"],
  },
  {
    id: "spec.previousDiagnostic",
    name: "command-spec-previous-diagnostic",
    scope: "editor",
    keys: ["Shift+F8"],
  },
  {
    id: "spec.format",
    name: "command-spec-format",
    scope: "editor",
    keys: ["Alt+Shift+F"],
  },
  {
    id: "spec.complete",
    name: "command-spec-complete",
    scope: "editor",
    keys: ["Ctrl+I"],
    macKeys: ["Meta+I"],
  },
  {
    // Primary+F in the editor: its search panel, before the global "Find in this region".
    id: "spec.find",
    name: "command-spec-find",
    scope: "editor",
    keys: ["Ctrl+F"],
    macKeys: ["Meta+F"],
  },
];

/** A command's default bindings on `platform`. */
export function bindingsFor(
  spec: CommandSpec,
  platform: Platform,
): readonly Chord[] {
  return platform === "mac" ? (spec.macKeys ?? spec.keys) : spec.keys;
}

/** The two region commands may use F6 and Shift+F6, which are otherwise reserved. */
export const REGION_COMMANDS: ReadonlySet<string> = new Set([
  "view.nextRegion",
  "view.prevRegion",
]);
