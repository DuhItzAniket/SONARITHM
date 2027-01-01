# Keyboard and navigation

> **Status:** Baseline v1 (2026-10-18). **Owner:** Accessibility lead.
> Related: [interaction and accessibility architecture](../architecture/08-interaction-and-accessibility.md) (NavTree, announcer, platform bridge), [desktop app](../architecture/09-desktop-app.md), [engine catalogue: AUDAXIS](../product/engines.md), [design rules](../research/design-rules.md) (A11Y-xx, SDR-xx), [research notes 03 §2, §4, §7](../research/notes/03-accessibility-hci.md), [sound design](sound-design.md), [design language](design-language.md), [accessibility conformance plan](accessibility-conformance-plan.md), [findings log](../research-paper/findings-log.md).

**This keymap is v0.** It is a proposal built from the published navigation research (Zong et al. 2022, Chart Reader, MAIDR, VoxLens, Data Navigator; summarised in [notes 03](../research/notes/03-accessibility-hci.md)). It has not been tested with SONARITHM users. B03 implements it; B07 validates it in co-design with blind and low-vision participants (A11Y-34). Every change after validation is logged as a finding (`F-###`) and in the change log at the end of this document.

## 1. Principles

| ID | Rule | Basis |
|---|---|---|
| KB-01 | Every action is a named command reachable from a menu and the command palette. Shortcuts are accelerators, never the only path. | A11Y-05; WCAG 2.1.1 |
| KB-02 | Single-character shortcuts (letters, including Shift+letter, and punctuation) exist only inside the chart explorer, and can be disabled as a group or remapped one by one. | A11Y-06; WCAG 2.1.4 |
| KB-03 | No default binding uses a screen-reader modifier: Insert or CapsLock (NVDA, JAWS, Narrator, Orca) or Ctrl+Option (VoiceOver). | A11Y-06; [notes 03 §4](../research/notes/03-accessibility-hci.md) |
| KB-04 | No Ctrl+Alt+letter (AltGr types characters on many layouts), no Ctrl+Alt+arrows (screen-reader table navigation, Windows Magnifier panning, some graphics drivers), no Alt+arrows on Windows and Linux (webview history; on macOS, Option+arrows are Jump, KB-07), no Ctrl+Space (input-method switching). | Section 12 |
| KB-05 | F6 and Shift+F6 cycle the fixed regions in a constant order. Tab never traps focus. | A11Y-05; [design language §4](design-language.md) |
| KB-06 | One modifier at most for frequent chart commands. No command depends on timing (no double-press, no long-press). | Motor access; WCAG 2.2.1 |
| KB-07 | Platform conventions apply: **Primary** = Ctrl on Windows and Linux, Cmd on macOS; **Jump** = Ctrl on Windows and Linux, Option on macOS (the platforms' word-jump modifiers). On macOS, Ctrl+arrows belong to Mission Control and Spaces, so Jump uses Option there. | Section 12 |
| KB-08 | Letters bind by character (an X is X on any layout). Punctuation and digits bind by physical key and display the localised label. Essential commands have a non-punctuation alternative. | Section 13 |
| KB-09 | Every shortcut is discoverable: menus and tooltips show the current binding, Shift+F1 lists all bindings for the focused scope, each key once with the command it runs there, and help (F1, or H in the explorer) explains them. | A11Y-30; WCAG 3.2.6 |

## 2. Scopes and focus

| Scope | Active when focus is in | Examples |
|---|---|---|
| Global | Anywhere in the main window (a text field keeps its own editing keys) | Palette, open, save, stop all audio, F6 |
| Region | A given region | Tab switching in the Workspace |
| Chart explorer | The explorer element in the Plot tab | Arrows, letters, Space |
| Table, Tree, Inspector, Editor | That widget | APG keys; CodeMirror keys |
| Overlay | An open menu, popover or dialog | Escape closes; arrows move |

Precedence, highest first: overlay → text input or editor → focused widget scope → region → global. An overlay or text field always keeps standard editing keys; for example Primary+Z in a text field undoes typing, not the project.

**As built (B02-T07).** `apps/desktop/src/commands` holds:
- the command registry, with the v0 keymap of §5.1–§5.2 as data;
- one keyboard dispatcher for the window;
- the command palette (React Aria Autocomplete; the result count is announced);
- the Shift+F1 reference.

While a dialog or menu is open, only overlay commands and `transport.stopAll` run, so no command moves focus out from under a modal. The one exception is help: F1 (`help.context`) also works in a dialog, where it opens over it and gives the focus back to it (§5.17). It does not work in an open menu or list. A text field keeps every key without Ctrl, Alt or Meta, except function keys. A lint test (`apps/desktop/test/commands.test.ts`) checks every default binding against KB-02, KB-03, KB-04 and the reserved keys of §13 rule 6, on Windows, Linux and macOS. The palette lists a command once its feature registers a handler (KB-01).

A dialog that starts in a field gives it the focus in the same step in which it opens, so a shortcut and what is typed right after it arrive there, after a press by a screen reader too (F-342).

**The chart explorer** is a single Tab stop inside the Plot tab. Tab and Shift+Tab leave it. Its keys only work when the screen reader passes keys through (NVDA and JAWS focus or forms mode, Narrator scan mode off, VoiceOver Quick Nav off, Orca focus mode). The explorer therefore exposes a role that makes NVDA and JAWS switch automatically; which role, and how Narrator and Orca behave with it, is decided in [08](../architecture/08-interaction-and-accessibility.md) and verified in the A02 spike and B07 [CHECK]. Help and the tutorial explain how to switch modes manually.

## 3. Regions and F6

| F6 order | Region | Lands on |
|---|---|---|
| 1 | Top bar | Last focused control; first time, the transport Play button |
| 2 | Project (left) | Selected tree item |
| 3 | Workspace (centre) | Chart explorer (Plot tab), focused cell (Table tab) or editor (Spec tab) |
| 4 | Inspector (right) | Last focused control; first time, the first section header |
| 5 | Status (bottom) | Latest announcement in the log |

F6 moves forward, Shift+F6 backward, wrapping. The order is the same at every breakpoint; in the Narrow layout, F6 also brings the target region into view ([design language §4.3](design-language.md)). The File menu (B05-T09) is before the transport in the top bar's Tab order, but the first F6 still lands on Play; with nothing to play Play is still there, unavailable, and its description says why (§5.15). Collapsed regions stay in the cycle as an "Expand" control. Each region is also a landmark, so screen-reader landmark navigation works in browse mode.

## 4. The NavTree and movement verbs

### 4.1 Levels

AUDAXIS builds the navigation tree from the dataset ([engine catalogue](../product/engines.md); A11Y-04). One shared cursor points at one node. Moving the cursor drives four outputs: a point cue (a short tone of the value), an announcement, the visual highlight, and the braille review line (A11Y-10).

| Level | Node | Children | Notes |
|---|---|---|---|
| 0 | **Dataset** (root) | Series 1…n, Axes, Insights, Filters | Announces the summary (A11Y-01, A11Y-02) |
| 1 | **Series** k | Segments | Segments are x-bins (for example months, or equal bins) or analysis segments. B03 builds even bins of at least 8 points, at most 12 per series, until co-design settles the size (OD-18) |
| 1 | **Axes** | X axis, Y axis | Extra grouping level, as in Chart Reader |
| 1 | **Insights** | Insight types (extrema, outliers, change points, trend segments) | Extra grouping level; insights come from ECHOMETRIC analyzers |
| 1 | **Filters** | One filter per series | Enter toggles a series in or out of playback and view |
| 2 | **Segment** / axis / insight type | Points / bins / insights | — |
| 3 | **Point** (or bin, or insight) | — | Leaf |
| Stage D | **Node** (networks) | Neighbours, Edges | Provisional; see 4.4 |

### 4.2 Verbs to keys

Notation: "Jump" is Ctrl on Windows and Linux and Option on macOS (KB-07).

| Verb | Key | Behaviour |
|---|---|---|
| Spatial: step | Left / Right | Previous / next node at the current level, in x order |
| Spatial: jump | Jump+Left / Jump+Right | Back / forward by 10 % of the nodes at this level (at least one) |
| Spatial: ends | Home / End | First / last node at this level |
| Local: in | Down, or Enter | Into the child that contains the current x position, else the first child. Enter also activates: on an insight it jumps to its data; on a filter it toggles; on a point it speaks the full verbose description |
| Local: out | Up, or Backspace | To the parent, keeping the x position |
| Lateral | PageUp / PageDown | Previous / next series at the same position: the same segment, or the point with the same x (nearest x if absent, and the announcement says "nearest") |
| Targeted: extremes | Jump+Up / Jump+Down | Maximum / minimum point of the current scope (selection if any, else the series), landing at point level |
| Targeted: insights | N / Shift+N | Next / previous insight in the current series, in x order. The cursor lands on the insight's point, with the landmark earcon, so repeated presses stay in the series |
| Targeted: landmarks | X, Y, I, F, D | X axis, Y axis, Insights, Filters, Dataset root |
| Targeted: go to | G | "Go to x" field (number, date or category); moves to the nearest point |
| Targeted: search | Primary+F | "Find value" field; moves to the next point equal to or crossing the value |
| Select | Shift+Left / Shift+Right; Shift+Home / Shift+End; Jump+Shift+Left / Jump+Shift+Right | Extend the selection by one node, to the first or last node, or by 10 %. The selection becomes the scope for playback, extremes and queries |

At a boundary the cursor does not move or wrap: the boundary earcon plays and the boundary text is announced (section 11). A verb that does not apply (for example lateral movement with one series) plays the invalid-action earcon with a reason.

Rationale: x maps to Left/Right because users build a spatial model of the chart (Zong et al. 2022); levels map to Up/Down so that "up" always means "zoom out"; series map to PageUp/PageDown as in MAIDR's layer keys; letter landmarks follow Chart Reader's "escape hatch" jump keys ([notes 03 §2](../research/notes/03-accessibility-hci.md)). This departs from the APG tree pattern, where Up/Down move between visible siblings; the role and its announced semantics are settled in [08](../architecture/08-interaction-and-accessibility.md).

### 4.3 Verb behaviour by level

| Level | Left/Right | Down/Enter | Up | PageUp/PageDown | Home/End | Jump+Left/Right | Jump+Up/Down |
|---|---|---|---|---|---|---|---|
| Dataset | Boundary | First child (Series 1) | Boundary | Invalid | Boundary | Boundary | Invalid |
| Series / Axes / Insights / Filters | Previous/next sibling | Child at current x | Dataset | Previous/next series (from a series) | First/last sibling | One sibling | Max/min of this series |
| Segment, axis, insight type | Previous/next | Point at current x, else first | Branch | Same segment in the adjacent series | First/last | ±10 % | Max/min of the series |
| Point, bin, insight | Previous/next | Speak full description (Enter); boundary (Down) | Segment | Same x in the adjacent series | First/last point of the series | ±10 % of the series | Max/min of the series |

Entering a child keeps the x position, so a user who drills from a series into a segment and then into points stays where they were in time.

At point level, the siblings are all points of the series in x order; segments only group them. Right at the last point of a segment continues into the next segment, and the new segment name is announced as context ("August"). This avoids a boundary every few points. Bins on an axis and insights in a type behave the same way within their branch.

### 4.4 Networks (Stage D, provisional)

No blind-user evaluation of network sonification was found, and graph concepts have no published polarity data ([research report](../research/research-report.md), "Blind users want an overview…"). The model below extrapolates from Data Navigator's node-edge navigation and is not validated:

| Key | Behaviour |
|---|---|
| Left / Right | Previous / next neighbour of the current node (ordered by edge weight, then label) |
| Down / Enter | Traverse to the focused neighbour; it becomes the current node |
| Up / Backspace | Back along the traversal history |
| PageUp / PageDown | Switch between the Neighbours and Edges lists |
| G | Go to node by name |

## 5. Complete v0 keymap

Columns give Windows and Linux bindings, then macOS where it differs. Command IDs are stable and are what users remap.

### 5.1 Global

| Command ID | Action | Windows / Linux | macOS |
|---|---|---|---|
| `app.palette` | Command palette | Ctrl+Shift+P (alternative Ctrl+K) | Cmd+Shift+P (alternative Cmd+K) |
| `file.new` | New project | Ctrl+N | Cmd+N |
| `file.open` | Open a project, data or chart file | Ctrl+O | Cmd+O |
| `file.save` | Save project | Ctrl+S | Cmd+S |
| `file.saveAs` | Save project as | Ctrl+Shift+S | Cmd+Shift+S |
| `file.export` | Export audio | Ctrl+E | Cmd+E |
| `edit.undo` / `edit.redo` | Undo / redo | Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z | Cmd+Z / Cmd+Shift+Z |
| `edit.find` | Find in focused region (tree filter, table search, value search in the explorer); as built, §5.18 | Ctrl+F | Cmd+F |
| `app.preferences` | Preferences | Ctrl+Comma | Cmd+Comma |
| `help.context` | Help for the focused element | F1 | F1 |
| `help.keyboard` | Keyboard reference for the focused scope | Shift+F1 | Shift+F1 |
| `view.zoomIn` / `zoomOut` / `zoomReset` | UI zoom | Ctrl+Plus / Ctrl+Minus / Ctrl+0 | Cmd+Plus / Cmd+Minus / Cmd+0 |
| `view.focusExplorer` | Move focus to the chart explorer | Ctrl+Shift+C | Cmd+Shift+C |
| `view.announcements` | Show and focus the announcement history | Ctrl+Shift+H | Cmd+Shift+H |
| `view.checks` | Go to the checks: what the perceptual lint found (§5.10) | — | — |
| `transport.playPause` | Play or pause from the cursor | Ctrl+Shift+Space | Cmd+Shift+Space [CHECK] |
| `transport.stopAll` | Stop all audio: sonification, earcons, self-voicing | Ctrl+Period | Cmd+Period |

The macOS binding for `transport.playPause` must be checked against system and input-method shortcuts in B03. Cmd+Period is the macOS cancel convention. Pressing Ctrl also silences NVDA and JAWS speech, which suits "stop all audio".

### 5.2 Regions and panels

| Command ID | Action | Windows / Linux | macOS |
|---|---|---|---|
| `view.nextRegion` / `prevRegion` | Next / previous region | F6 / Shift+F6 | F6 / Shift+F6 (Fn+F6 on keyboards with media-key defaults) |
| `view.menuBar` | Focus the menu bar | F10 or Alt | System: Ctrl+F2 (with keyboard navigation enabled) |
| `view.contextMenu` | Context menu for the focused item | Shift+F10 or Menu key | Shift+F10 |
| `view.nextTab` / `prevTab` | Next / previous tab in the focused region (Plot · Table · Spec; Announcements · Diagnostics) | Ctrl+Tab / Ctrl+Shift+Tab | Ctrl+Tab / Ctrl+Shift+Tab |
| `view.toggleRegion` | Collapse or expand the focused side region | Ctrl+Shift+Backslash | Cmd+Shift+Backslash |

Splitters follow the APG window-splitter pattern: arrows resize in 8 px steps, Enter collapses or restores (A11Y-26).

### 5.3 Transport

| Command ID | Action | Scope | Key |
|---|---|---|---|
| `transport.playPause` | Play or pause from the cursor (plays the selection if one exists) | Chart explorer, Table | Space |
| `transport.playScope` | Play the current series (or selection) from its start: the overview (A11Y-09) | Chart explorer | Shift+Space |
| `transport.stop` | Stop | Chart explorer | Escape (see precedence below) |
| `transport.faster` / `slower` | Playback speed up / down one step (as built below) | Chart explorer, toolbar menu, palette | Shift+Up / Shift+Down |
| `transport.normalSpeed` | Playback speed back to normal | Toolbar menu, palette | (unbound) |
| `transport.legend` | Play the auditory legend: axes, ranges, units, polarity (SDR-18) | Chart explorer | L |
| `transport.loop` | Loop on or off | Toolbar, menu, palette | (unbound) |
| `transport.louder` / `transport.softer` | SONARITHM's own volume up or down by 2 dB (HS-06); each says the volume it gave (B07-T01) | Tutorial tab, palette | (unbound; a key waits for the B07 key matrix) |
| `stream.connect` | Connect to a live stream: the source, then the consent prompt, before anything opens (ADR-0012; B06-T06) | Palette | (unbound) |
| `stream.listen` | Listen live: start or end listening to a stream (§5.16) | Streams tab, palette | (unbound) |
| `stream.setUp` | Set up live listening: choose again what to hear of a stream (§5.16) | Palette | (unbound) |
| `transport.back` / `transport.forward` | Seek 5 seconds back or forward: scrubbing without a drag (A11Y-26; B06-T06) | Toolbar, palette | (unbound) |
| `transport.goToTime` | Go to a typed time, in seconds or minutes and seconds (B06-T06) | Toolbar, palette | (unbound) |
| `transport.level` | Say whether sound goes out, and its level: one answer, over the sound (§9.2 item 4) | Palette | (unbound) |
| `audio.levelUp` / `levelDown` | Sonification level ±1 step | Toolbar slider, menu, palette | (unbound; open question for B07) |

Escape precedence in the explorer: close an open overlay → stop playback → clear the selection → nothing. Because some screen-reader configurations may consume Escape to leave focus mode [CHECK in A02], stopping never depends on Escape alone: Ctrl+Period (Cmd+Period) and the toolbar Stop button always work.

**Playback speed, as built (FR-050).** The transport toolbar's Speed menu offers 0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3 and 4 times normal, within the 0.25 to 4 that the app core accepts; the steps are a proposal, and 1 is the default. Faster and Slower move one step, count from a step that is not answered yet, and say so at the ends. A change is said once, politely, from the app core's reply ("Playback speed 1.5 times normal"). The speed lasts for the session, also when another Score is loaded, and is not saved. **Pitch:** a speed changes when tones, glides and earcons sound, never their pitch; audified data is read faster or slower as a recording is, so its pitch changes with the speed ([06 §5](../architecture/06-audio-engine.md)). The menu says both. While a live stream is heard the speed cannot be changed: the button stays in the Tab order, its description says why, and a press or a command says it too.

The steps below are for the rate in points per second, which belongs to the spec's pace and has no command yet. Rate steps (proposal): 1, 1.5, 2, 3, 4, 6, 8, 12, 16 points/s. The default is 3 points/s, inside the 2–4 points/s overview guidance (SDR-19). Moving above 8 points/s announces the rate with the guidance ("12 points per second, above the 8 points per second guidance").

### 5.4 Chart explorer

Movement keys are in section 4.2. The remaining explorer commands:

| Command ID | Action | Key |
|---|---|---|
| `nav.whereAmI` | Where am I (section 6) | W |
| `nav.repeat` | Repeat the last announcement | R |
| `nav.compare` | Compare: read every series at the current x | C |
| `query.menu` | Open the query menu (section 7) | Q |
| `map.flipPolarity` | Flip polarity of the current series; P again flips it back (SDR-15). The profile keeps it (§5.19), so Undo does not reach it | P |
| `plot.zoomToNode` / `plot.zoomOut` | Zoom the plot to the current node or selection / zoom out one step (keyboard alternative to drag zoom; A11Y-26) | Z / Shift+Z |
| `help.explorer` | Explorer help, the same as F1 here (§5.17) | H |
| — | Leave the explorer (reserved; not remappable) | Tab / Shift+Tab |

Letters used in the explorer: B, C, D, F, G, H, I, L, N, P, Q, R, S, T, V, W, X, Y, Z. Free: A, J, K, M, O, U. Reserved: E (edges, for networks).

### 5.5 Modalities and verbosity

Each output modality toggles independently and shares the one cursor (A11Y-10). Settings persist per user profile. The letters follow MAIDR's B/T/S toggles, which MAIDR's blind participants used ([notes 03 §1](../research/notes/03-accessibility-hci.md)).

| Command ID | Action | Explorer key | Elsewhere |
|---|---|---|---|
| `mod.speech` | Speech and text announcements on/off | T | Top-bar toggle, View menu, palette |
| `mod.verbosity` | Verbosity terse ↔ verbose (A11Y-12) | Shift+T | View menu, palette |
| `mod.sonification` | Sonification (point cues and playback) on/off | S | Top-bar toggle, View menu, palette |
| `mod.braille` | Braille output on/off | B | View menu, palette |
| `mod.brailleMode` | Braille review line ↔ sparkline (A11Y-21) | Shift+B | View menu, palette |
| `mod.visual` | Visual highlight on/off | V | View menu, palette |
| `mod.haptics` | Haptics on/off (where hardware exists) | (unbound) | View menu, palette |
| `mod.reset` | Reset the toggles to the profile's defaults | (unbound) | Palette |

Turning speech off does not silence the screen reader; it stops SONARITHM sending announcements. Every toggle is announced with the mode-change earcon and written to the log: "Speech off" before speech goes quiet, "Speech on" after it returns.

A toggle is an explicit choice, so it sits above the profile and the project and is saved with the user's settings (ADR-0017 "Modality toggles"); `mod.reset` returns to the profile's values. Speech, sonification and braille cannot all be off at once: the toggle that would do it is refused and the refusal is spoken (`SNR-APP-094`; INFER, OD-30). With speech off, errors and alarms are still spoken (INFER, OD-30). The same holds for the announcements the UI makes itself, such as "Spec applied": they go to the log only, except those that say that something was refused, failed or is missing. The spec editor's status line follows speech too (§5.9).

### 5.6 Table view

The Table tab is a React Aria `Table` following the APG grid pattern (A11Y-03).

| Key | Action |
|---|---|
| Arrows | Move between cells; row and column headers are announced |
| Home / End | First / last cell in the row |
| Primary+Home / Primary+End | First / last cell of the whole table, loading that window; from a column header too. The last one pressed wins, also while a window is still loading. The arrows, Page Up, Page Down, Home and End pressed while it loads start from the cell it goes to, and only the cell they end on is read. Leaving the table meanwhile keeps the focus where you went, and nothing is said |
| PageUp / PageDown | Previous / next page of rows; on the first or last loaded row, the previous or next window of rows (B04-T05) |
| Space | Play or pause from the focused row |
| Enter (on a column header) | Sort |
| Primary+F | Find in the table (§5.18) |
| F3 / Shift+F3 (macOS also Primary+G / Shift+Primary+G) | Next / previous match (`table.findNext`, `table.findPrevious`) [CHECK] |
| Go to row… (command palette) | Load the window that holds a row number and focus that row, in the same column |

The table holds a window of rows. Its first column, a row header, is each row's number in the whole table, and a line above the grid gives the loaded range ("Rows 1 to 1,000 of 1,000,000"), announced politely when the window changes (09 §3, B04-T05). When rows cannot be read, the table, its order and the focus stay where they are: "Rows 1,001 to 2,000 could not be read. You are still on row 1,000.", with a plain reason where one is known. It is an error, so it is spoken with speech off too, once per press; pressing the key again tries again. A person on no row (a column header, another region) hears the first sentence only. When no rows can be shown at all, the tab says "The table could not be read." and has a Try again button, which keeps the focus until the rows are there; then the first cell has it. The app core's own message is never shown.

The focused row is the shared cursor (A11Y-11): moving it moves the plot highlight and the explorer cursor, and plays the point cue if sonification is on. The move is not announced, because the screen reader reads the focused row (ADR-0017 "Cursor", INFER, OD-30). The cursor's row is shown selected, and the Status region's readout and breadcrumb follow it. A cursor moved elsewhere never moves the focus (B04-T06). Moving within the focused row, or back to it, then makes that row the cursor again; a dialog giving the focus back to it does not, so "Next at this level" run twice from the palette goes two rows on (F-246).

### 5.7 Project tree

**As built (B05-T09, F-300):** a list of the open data, not yet a tree. The Project region's **Open data** section has each file's name, its rows, and two buttons, named with the file:

- **Show** shows it in the workspace. It is a toggle button, pressed for the dataset that is shown, so the state says which one it is; the words "Shown now." say it too. The focus stays on it.
- **Close** closes it. It asks first only when something would be lost, and says what: the spec plays it, its corrections or its calibration go, or there is no file to open it from again. **Cancel** has the focus. Undo does not bring it back (OD-32), and the question says so. Afterwards "b.csv closed." is said, with the name of the dataset shown instead if it was the shown one. The focus moves to Show of the next item, so that a second Enter closes nothing, or to the project's name when none is left.

Two files of one name are "temps.csv (1 of 2)" and "temps.csv (2 of 2)", in the order they were opened; no folder is shown (rule 9).

The plan for the tree: APG tree pattern via React Aria `Tree`.

| Key | Action |
|---|---|
| Up / Down | Previous / next visible item |
| Right / Left | Expand or enter / collapse or go to parent |
| Home / End | First / last item |
| Type characters | Type-ahead |
| Enter | Open the item in the Workspace (dataset → Plot; spec → Spec) |
| F2 | Rename |
| Delete | Remove from project (undoable; confirmation for data sources) |
| Shift+F10, Menu key | Context menu |
| Primary+F | Filter the tree |

### 5.8 Inspector

| Key | Action |
|---|---|
| Tab / Shift+Tab | Next / previous control |
| Enter or Space on a section header | Expand or collapse the engine section |
| Slider: Left/Down, Right/Up | Decrease / increase by a small step |
| Slider: PageDown / PageUp | Decrease / increase by a large step |
| Slider: Home / End | Minimum / maximum |
| NumberField: Up / Down | Step; typed values accept units ("1.2 kHz") and, without a step, an exponent ("1.5e-7"). Every digit typed is kept (F-351) |
| Space or Enter on a toggle | Toggle (for example polarity flip) |

Slider announcements always include value, unit and range ("Pitch range maximum, 1400 hertz, 65 to 1480") following Ableton Live's option to speak slider minimum and maximum ([notes 05 §8](../research/notes/05-desktop-frontend-stack.md)).

**As built (B05-T02).** The inspector's ranges and pace are number fields, not sliders (a slider over 20 Hz to 20 kHz is coarse by keyboard and chatty in speech; coordinator, 2026-11-26). Each is a spin button that says its name, its value with the unit in words ("Pitch range high, spin button, 1,400 hertz"), then its description: the limits and any default ("20 Hz to 20,000 Hz. Default (SDR-08)."). Up and Down step, PageUp and PageDown take ten steps, Home and End move the caret; typing takes the unit and SI prefixes ("1.2 kHz" is heard as "1,200 hertz" once committed), and the words the field shows or says, so that only the number need be changed (F-391); Enter or leaving the field commits. An entry that is not a number keeps the last valid value and says why. Polarity is a toggle group: arrows move between Automatic, Positive and Negative, and Space or Enter picks one. Primary+Z in a number field undoes its typing; elsewhere in the inspector it undoes the last spec change, by name.

**Leaving Presentation mode (F-341).** A scale and the other musical settings are allowed only there (SDR-10). Another mode, chosen in the Inspector, by its reset or from the palette, removes them with the same edit. After "Analysis mode." this is said: "The scale was removed, because only Presentation mode has one. Undo brings it back."

**Music, AXONOTE (C04-T09).** The section after "Context cues". Every change in it is one undoable edit of the spec.

- **Instrument** is a select for the track that is chosen in Mapping, in every mode, since an instrument changes no value. Its description says what the instrument sounds like, that it is a proposal if no rule backs it, and where the value comes from.
- **Hear this instrument** plays three notes. Nothing is played on focus or while the arrows go through the list (A11Y-15). While something plays, while a stream is listened to and with sonification off nothing sounds, and the reason is said.
- **Scale** is there in Presentation mode only (SDR-10). In the other modes a sentence says why, with the button "Change to Presentation mode"; after it the focus is on the scale (KB-05). There is no disabled control that nobody would find.
- **What a scale costs** is said before it is chosen: "Major pentatonic, 9 pitches". The description of the chosen one goes on: "9 different pitches between 400 and 1,400 hertz. Values can sound the same if they lie closer together than 15 percent of the range. Each pitch moves by up to 165 cents."
- **Starts on** has the twelve notes in words, "C" and "C sharp, D flat". A scale or tuning that only the spec can state is shown as "Custom, from the spec" and stays until another scale is chosen; a tuning stays also then.

**Where a value comes from (B05-T10, F-340).** The description ends with "Default (SDR-19)." for a value that the spec leaves open, "From your profile." or "From this project's profile." for one that a profile fills in there (pitch range, pace, ticks, reference tone), and nothing for one that the spec has. Only the last can be reset. A change in the Inspector goes into the spec, which wins over every profile.

**The mark "Audification" (F-324)** takes no channel but loudness. Choosing it removes the others with the same edit and says which: "Removed, because the new mark does not take it: Pitch." Choosing another mark for an audification removes its speed-up in the same way.

**The audification calculator (F-324).** Under the readout is one button. **Make an audification** is there while the project's spec has no audification of the shown data. Its description says what it will do: "Plays level as one sound at speed-up k 28,800,000." It goes on as in §5.15 when a spec is replaced, the mode changes or a live stream is heard. Afterwards "Ready to play: level as an audification, 11 seconds." is said once, and the focus moves to Play, because the button has gone (KB-05). When no sound can be made, everything stays as it was, with the focus on the button and the reason beside it. Then **Apply k to track …** is in its place; it compiles the spec, says "Track audification now plays at speed-up k 57,600,000." and, when something was playing, that playback paused. Without a readout, or with a k that nobody could hear, there is no button, and the reason is in words. When the button that has the focus goes away, because another file is opened or the audification is undone, the focus goes to the button in its place, or to the calculator's heading when there is none (F-329).

**Speed-up k (F-326).** A k that was typed, or set with the seismic button, belongs to the data that was shown then. Other data starts with the app's own k; the typed one is there again when its data is shown again, until the project is closed. The field's description then goes on: "You set this one, for this data only. Empty the field to use the app's own." It does not change while the focus is in the field, because some screen readers would read it again over the summary of the new k.

### 5.9 Spec editor

The Spec tab uses CodeMirror 6 with its standard editing keys.

| Key | Command | Action |
|---|---|---|
| Primary+Enter | `spec.apply` | Apply the spec (set it, then compile), and say the outcome |
| F8 / Shift+F8 | `spec.nextDiagnostic` / `spec.previousDiagnostic` | Next / previous diagnostic, said with its severity, line, column, code and message |
| Primary+F | `spec.find` | Search panel (CodeMirror's); F3 and Shift+F3 find next and previous; Escape closes it |
| Shift+Alt+F (macOS Shift+Option+F) | `spec.format` | Format document (one undoable edit) |
| Primary+I | `spec.complete` | Show completions from the spec schema. Ctrl+Space is never bound (KB-04, input methods) |
| Primary+Z / Primary+Y, Primary+Shift+Z | CodeMirror | Undo and redo typing, said as "Undid a text edit."; with no typing left to undo, the key reaches the app's `edit.undo` and steps the spec history |
| Tab | — | Moves focus out of the editor. Tab is not indentation (no opt-in yet) |

**As built (B05-T03).** The bindings above are registry commands in the `editor` scope, so the palette lists them and they can be remapped; CodeMirror keeps its editing and selection keys, and a key it handled never also runs a global command. Completion opens only on request: a list that opens while typing interrupts speech, so opening while typing is off by default (INFER; checked in the OD-30 walkthrough); Preferences › Spec editor turns it on (`editor.autoComplete`). "Edit the spec" (`spec.edit`, unbound) selects the Spec tab and focuses the editor from anywhere. [CHECK] in B07: Primary+I and Shift+Alt+F against NVDA, JAWS and Narrator in focus mode, and Cmd+I and Shift+Option+F with VoiceOver; no default conflict is known.

**Problems while typing, and speech off (INFER, OD-30; F-238).** The status line above the editor ("1 error, 0 warnings, 0 notes.") is the editor's description. NVDA reads it on entering the editor and again each time it changes, which is after each pause in typing. With speech off it is no longer the description, so it stays on the page and is not read by itself. That includes "1 error": a spec being typed has errors most of the time, so saying them would bring back what speech off is for, and nothing has been refused yet. Errors stay within reach: Apply says that the spec does not compile, F8 and Enter in the Diagnostics tab go to an error and say it with speech off too (a warning or a note goes to the log only), and the line can be read in browse mode.

### 5.10 Status region

| Key | Action |
|---|---|
| Up / Down, Home / End | Move through log or diagnostics entries |
| Enter on an announcement | Move the cursor to the data node it describes |
| Enter on a diagnostic | Go to its source (spec range in the editor, or the data node) |
| Primary+C | Copy the entry text |

**Checks tab (C05-T11).** What the perceptual lint found in the last compile, with what can be done about each finding. `view.checks` ("Go to the checks", no default key) opens the tab and focuses its heading.

| Key | Action |
|---|---|
| Up / Down, Home / End | Move through the findings; the list is one Tab stop |
| Enter | Go to the finding's place in the spec, as in Diagnostics |
| Right / Left | Go to the finding's buttons and back |

- **The buttons:** "About SDR-27" for each rule it cites (the text of the rule, how binding it is and what it rests on); "Turn off SDR-27 for track rain…", or for this spec, which asks for the reason that the spec then keeps (and says when it also raises a spec of version 0.1 to 0.2; one Undo takes back both); and last, on a line of its own, the fix.
- **The fix** names its outcome: "Fix: pitch range back to the default (400 to 1,400 hertz)". The app tries it on a copy of the spec first, so the line says "Looking for a fix…" until then, and "No automatic fix." when no single edit settles the finding. A finding that needs a decision about the data has no such line.
- **When the fix comes,** nothing is announced, no row moves and the focus stays. The row's name for a screen reader takes the new words only when the focus has left the row, because NVDA reads a changed name of the focused element aloud.
- **Every change is one undoable edit,** compiled at once and said once: "Fixed: pitch range back to the default (400 to 1,400 hertz). Spec applied. Compiled 1 track, 12.5 seconds." The focus goes to the row that takes the finding's place, else to the heading.
- **Too late:** the app core refuses a fix for a spec that has changed or was compiled again since. "Not changed: …" is said, and the list is read again.
- **After an edit elsewhere** the findings are of the compile before. The tab says so and has "Check now", which compiles.
- Notes about defaults stay in Diagnostics.
- F6 goes from region to region and does not stop inside this tab. The list is one Tab stop, so Tab leaves it for the next control without passing the rows.

**Streams tab (B06-T06).** Each open live stream is a group named by its address, with its status in words and four controls: Listen live (§5.16), Pause and Hide notices (toggle buttons with a pressed state) and Stop. After a connection the tab is shown and the focus is on the new stream's Listen live. Tab and Shift+Tab move between them; Space or Enter presses one (A11Y-16, T-14). Turning Pause or Hide notices off leaves the other as it is. After Stop the focus moves to the next stream's Listen live, else the previous one's, else the "No live stream is open" text, so it is never lost. A control that fails says why, assertively.

**Tutorial tab (B07-T01).** The tab is always there. It holds the step, what to do, its text and its buttons; the step itself is done in the app's own controls, from anywhere. No step has a time limit, and nothing starts a sound by itself. When a step's button goes away with the step, the focus goes to the next step's heading; otherwise the focus stays where it is. What a step says waits until nothing sounds (§9.2 item 5). In the two steps of practice the tab has the question and a field or three choices for the answer; Enter in the field answers, and the focus stays there. When "Answer" goes away, the focus goes to "Next one" or "Go on" in its place; when "Next one" goes, to the next round's field. An answer that cannot be read is asked again. Two steps are done in the chart explorer, with its own keys: in "Move through the chart" the person goes down to a month and on past the last or first one; in "Ask the chart" they go to the warmest month, ask "Where am I" and go to month 3. The next thing to do is said after the value, and the focus stays in the explorer. "Skip this step" is in every step but the last, so it keeps the focus; a key that is held down skips one step. Four commands, all unbound: `tutorial.start`, `tutorial.continue` (only when there is a step to go on with), `tutorial.show` and `tutorial.sayStep`. The Project region offers the tutorial, without a dialog and without an announcement, until the person ends or refuses it.

**Scrubbing (B06-T06; A11Y-26).** Scrubbing means moving the playhead to another point in time. Its non-drag alternatives are the transport toolbar's Back 5 seconds and Forward 5 seconds (`transport.back`, `transport.forward`) and Go to time… (`transport.goToTime`), which takes seconds (75) or minutes and seconds (1:15), with a point or the locale's decimal separator. Back and Forward move 5 seconds from where the playhead really is, not from the last position the UI was told about, and quick repeated presses add up. Every seek stays inside the Score; while playback is live, it stays inside the band the app core keeps behind the newest data, from 4 s to 0.5 s before it, which the app core reports as `TransportState.liveBand` (ADR-0017). Go to time shows that range rounded inwards to a tenth of a second; a time outside it is refused in the field and nothing moves. Each seek says, once and politely, the position the app core reports after it ("At 42 seconds"). Seeks have the live kind `transport-position`, so repeated ones keep one history entry (§9.1). None has a default key (§13 rule 10).

### 5.11 Chart image calibration (C02-T10)

"Open chart image…" (`chart.openImage`, palette only, no default key) opens a dialog in two steps (ADR-0017 "Raster calibration"). It adds no global key: every key is a React Aria control's own.

1. **The file:** a text field for the image's full path (the app has no file chooser yet), then Open. The focus starts in the field.
2. **Calibration.** The focus moves to the first crosshair slider. The Tab order is:
   1. **Crosshair x (pixels) and Crosshair y (pixels):** sliders (APG Slider).
      - **Keys:** arrows move one pixel; Page Up and Page Down take larger steps; Home and End go to the edges.
      - **What each says:** "Pixel 212", or "Pixel 212, value 3.5" once its axis is calibrated.
      - **The image:** not focusable. Its text alternative names it and gives its size, and a click on it moves the crosshair there (A11Y-26).
   2. **Pixel x and Pixel y:** number fields bound to the same position, for typed coordinates.
   3. **The scale of each axis:** selects. Linear, Logarithmic, Date, and Category for the x axis only.
   4. **Area to read:** radio buttons (APG Radio Group; the arrows move the choice): the anchors' area (the default), the plot area found from the axis lines (disabled when none was found), or the whole image (#516).
   5. **The new anchor:**
      - its axis (a select);
      - its value: a number, or the text of a date or label, which the app core reads;
      - Add anchor at the crosshair, which says "x1 added." and empties the value field.
   6. **Each axis's anchors:** a list, each row named "x1: pixel 20, 100, value 0", with Delete, which says "x1 deleted." The focus then moves to the next anchor's Delete, else the previous one's, else Add anchor (or the value field while Add is disabled).
   7. **The checks:**
      - each axis's state ("x axis: 2 anchors fit within 0.1%") and any refusal;
      - said politely only when they change.
   8. **Cancel, then Read the chart.**
      - **Read the chart** says the extraction summary once the chart opens.
      - **With too few anchors** it says why instead, once, as an alert.
   - **Escape** cancels at either step and returns the focus to where the dialog was opened from.
   - **Marks** on the image tell axes apart by shape and label (squares and "x1", circles and "y1") as well as colour.

### 5.12 Correction view (C02-T11)

The **Points** tab of the Workspace, after Plot, Table and Spec, is there for a dataset read from a chart (ADR-0017 "Chart points and edits"). It adds no global key; every key is a React Aria control's own. Two palette commands, with no default key:

- **"Points"** (`view.points`) selects the tab and moves the focus to the selected point's row, or the first row.
- **"Next point of lowest confidence"** (`points.nextLowestConfidence`) selects the tab and moves the cursor to the next point, after the cursor, in a series' lowest-confidence stretch: the stretch announcements name (C02-T09, OD-07). The point is said as a move on the plot is, and its row takes the focus.

The Tab order is:

1. **The overlay** (raster charts only): the image with a mark per point. A hollow circle is an estimate, a square an edited point, a filled circle any other, and the cursor's point is ringed. The image is not focusable: its text alternative names the chart and the points marked, and a click chooses the nearest point (A11Y-26).
2. **The points table:** a React Aria `Table` (APG grid), with the keys of §5.6 but those of Find and "Go to row…" (§5.18).
   - **Columns:** point (`Series 1#3`, the row header), series, x, value, provenance in the words speech uses, and lowest confidence.
   - **Sorting:** Enter on a header sorts; by provenance, the least certain points come first.
   - **The cursor:** the focused row is the shared cursor. Focusing it plays the point's cue, and the screen reader reads the row.
3. **The selected point** (the row last focused or the mark last clicked, or where the cursor was moved elsewhere since): "New value", then **Correct value**, which says the point from the new reading ("Series 1#3: 50, edited"); and **Delete point**. After a delete the focus moves to the next point's row, or to the previous one when the deleted point was the last, and both are said: "Series 1#3 deleted. Series 1#4 selected."
4. **Add a point:** series (a select), x (a number as the locale writes it; anything else, such as a label, a date or "0x10", is text read in Rust), value, then **Add point**.
5. **The correction file:** "Export to" (a full path), Include notes, Include the image (PNG only), **Export**; then "Import from", **Preview**, which says what the import would do, then **Import** or **Cancel**. An export over an existing file first asks in an alert dialog, "corrections.json already exists. Replace it?", with **Cancel** focused, so Enter keeps the file.

The form, the selected row, the ring on the image and what is said always name the same point, and only that point is edited (F-246):

- **At once:** the selection does not wait for the app core's report, and it is a point's ID, so an undo that numbers the rows anew keeps it.
- **A dialog that closes** gives the focus back to its row, which the screen reader reads, so that row's point is selected again. The shared cursor stays where it was until the focus moves.
- **A selected point that is gone** (an undo of its adding) is not replaced by another. The form says "+e1 is no longer in the chart. Select a point in the table.", keeps the focus, and a press edits nothing and says the same as an alert.
- **A palette command** that would move the focus into the table leaves it alone once the person has moved it elsewhere.

While a correction is under way, a press of any of its buttons does nothing: no button is disabled under the focus, and a second Delete never deletes another point. The points are read again after every change, here or elsewhere (undo, redo, an import), so a row never names a point that is gone; an edit made on a value that has since changed is refused (`SNR-APP-098`). Each correction is named in the undo history in the interface's language ("Correct Series 1#3 to 50").

After a correction, an undo or redo, or an import, the applied spec is compiled again if it reads the chart, so **Play** gives the corrected values. If it was playing, it pauses at its position: "Playback paused to use the corrected values." While a live stream is monitored, the compile waits until that stops, which is said once: "Corrections are kept and will be heard after live monitoring stops." Nothing more is said when it succeeds. New warnings are said; a failure is said as an alert: "The corrections are kept, but the spec could not be compiled with them. Playback and exports still have the old values.", then its cause (ADR-0017 "Chart points and edits").

A correction that does not apply, and any failure, is said once, as an alert. Points that could not be loaded say so, not that the dataset is not a chart. A reopened project shows its points read-only: the forms are not there until the chart file is opened again.

### 5.13 Opening a project, data or chart file (C01-T13, B05-T09)

`file.open` (Ctrl+O, Cmd+O; "Open a project, data or chart file…" in the File menu and the palette) opens a modal dialog (APG Dialog). Focus starts in its **File** field.

1. **File:** the full path of a project (`.sonarithm`), a data file (CSV, TSV, JSON, NDJSON, Parquet, Arrow, XLSX, ODS) or a chart file (SVG, PDF, HTML, PPTX, DOCX, or chart JSON). Enter opens it.
2. **Choose…** opens the system's own open dialog for one file, showing projects, data and charts together, or one kind (ADR-0033's amendment). A chosen file opens at once; a cancelled dialog changes nothing.
3. **Cancel** and **Open.** Escape closes the dialog.

A press while a file is opening does nothing; no button is disabled under the focus. A failure is said once, as an alert in the dialog, naming the file alone: a file that cannot be read, a damaged or missing project, or a chart image ("Open chart images with "Open chart image…"").

A file **dropped on the window** opens the same way, without the dialog. When several are dropped, the first opens and "Only one file opens at a time: rain.svg is opening." is said assertively, so the chart's summary that follows cannot replace it before it is heard.

What follows an open:

- **A project** replaces the session, so unsaved changes are asked about first (§5.14), over this dialog. Cancel there leaves the dialog open with its path.
- **A chart:** its extraction summary ("36 points: 0 exact, 36 calibrated, 0 estimated, median confidence 0.99") is said once by the app core and kept in the announcement history (A11Y-24). The chart's chart-type spec is applied as one undoable step, so the explorer (§5.4) opens on the chart, and the Plot tab is selected. The focus stays where it was; "Go to the chart explorer" reaches it.
- **A data file:** "temps.csv opened: 3 rows. To hear it, use "Choose what to hear" in the File menu." The spec is not changed. Data with nothing to hear says so instead (§5.15). A function made with "New function…" says the same after its summary.
- **A function** says what was found first, then what it is: "3 zeros, 1 local maximum, 1 inflection point, 1 local minimum. f(x) = x^3 - 3*x from x = -3 to 3, 1000 samples." An expression of more than 60 characters is said up to one of its operators, never within a number or a name, and called shortened: "f(x), shortened, starts with sin(1000*x)*cos(x), from x = …". The whole one is in the dialog ("Reads as: …") and in the Inspector (INFER, ours; to be heard with HP-22).
- **Names in a function (C03-T08):** in "New function…" the expression may have names that stand for numbers. One that has no value yet is refused in words: "a is not known (at character 1). Check the spelling, or set a value for it with the next button." The next Tab stop is that button, **Set a value for a**. It puts the field **Value of a** in its place, with 1 in it, and hands it the focus with the 1 selected. The expression is then checked again, up to the next name. No name becomes a number without this step, or a mistyped "pie*x" would open as another function. A field goes away with its name and comes back with its value when the name does. An unknown function, such as sn(x), has no button. **Sampling** chooses between a number of samples and **Step in x**, which starts near a thousandth of the range. The values are said with the function: "f(x) = a*x^2 + b with a = 2, b = -3 from x = …"; more than three are counted instead (INFER, ours; to be heard with HP-22).
- **A function that takes long:** when Open has not finished after one second, "Computing the function…" is said once, politely, and stays in the dialog until it closes (INFER). It is said also when the dialog was closed meanwhile, because the function still opens; if it then fails, that is said too. A function that opens sooner says nothing of it.
- **A chart image read after Cancel** (§5.11): the app core may already have said its summary; the dataset is closed again and "Read cancelled: rain.png was not opened." is said last.

The table (§5.6) shows each value's provenance in its own column.

### 5.14 Projects (B05-T09)

The project's commands are in the File menu and the palette: `file.new`, `file.open`, `file.openRecent`, `file.save`, `file.saveAs` and `data.relink`. `file.openRecent` and `data.relink` have no keys; each opens a dialog with a list (APG Grid), where Enter chooses, and says so when the list is empty.

Every question is a modal dialog. **Escape is always Cancel, and Cancel changes nothing.**

1. **Unsaved changes.** New, Open, Open recent, Recover and closing the window ask "Save the changes to Rainfall?" with **Save**, **Don't save** and **Cancel**, which has the focus. A file that was only opened is no change, so nothing is asked. Edits in the Spec tab that are not applied are asked about first: **Discard** or **Cancel**.
2. **Save as** asks for a full path, or **Choose…** opens the system's own save dialog. When the project has data that came from a file, a radio group offers "Include the data" and "Link to the data files", each described by the files it means, by name, and by what it means for whoever gets the file: "Includes the data of: a.csv, b.csv. Anyone you give the file to can read it." The focus starts there, so the names are heard first. Data the spec does not use is named too, with a **Close** button for each, which leaves it out (F-300). An existing file is replaced only after "rain.sonarithm already exists. Replace it?", with **Cancel** focused.
3. **Save** writes to the project's file. It asks, with the same radio group, when the project has data that was never saved with it and no choice was made yet, and whenever a newly opened file would be copied into a project that includes its data; the question names only the new files (F-301). New links and functions are not asked about, but are named in the result: "shared.sonarithm saved. It now links to: more.csv."
4. **Closing the window** while a question is open says "The window stays open until you answer this dialog."

The **Project region** holds the project's name (a heading), then "Unsaved changes", "Saved" or "No changes yet" in words; the window's title has both too. Below them, when there is something to show:

- **Recovered work,** after a session that did not close properly. It is announced once, politely, about a second after the start, and appears at that moment, so the focus stays where it started. Each session has a button, "Recover the work from Dec 26, 2026, 9:41 AM"; **Discard** deletes them all, after a question with **Cancel** focused.
- **Open data:** see §5.7.
- **Unavailable data:** each file's name, and a **Check and relink this file** button described by it. The app reads the file again and asks with what it found: whether the file has changed, or that the project has no record to compare it with, and both row counts, saying so when they differ. **Cancel** has the focus.
- **Notes:** what the app core reported about the project.

When a button that was used goes away, as after Recover or Relink, the focus moves to the project's name (KB-05). Each outcome is said once, with file names only: "Rainfall opened.", "rain.sonarithm saved."

### 5.15 Choosing what to hear

An opened data file or function makes no sound until a spec says which value to play. `data.quickSpec` (no key; "Choose what to hear…" in the File menu and the palette, and as a button in the empty Spec tab, the Inspector without a spec, and beside the chart explorer) opens a modal dialog (APG Dialog):

1. **Value:** the fields with numbers. **X axis:** the field to play it along, a number or a date, never the value itself. Both start with what a time series means: the y field over the x field, else over the first date, else over the first number.
2. **Make the sound** has the focus, and its description says what it will do: "Plays temperature along time, from temps.csv." So Enter alone is enough. When the project has a spec already, the description goes on: "This replaces the project's spec; Undo brings the old spec back." When that spec is in Presentation or Monitoring mode, it adds: "This also changes the mode from Presentation to Analysis." The app core says the new mode when it changes (SDR-36).
3. The app core makes the spec (`spec_quick`, which picks every sound default) as one undoable edit, and it is compiled. "Ready to play: temperature, 12.5 seconds." is said once, politely. When no sound can be made, the edit is undone and the dialog stays open, with the focus where it was and an alert that says why in words, read with speech off too: "The sound could not be made, and nothing was changed. …" For a sound of more than 6 hours it says how long it would be and what can be done from here: open a file with fewer rows, or make an audification in the Inspector, with its length (F-324). If the button that opened the dialog has gone, the focus moves to Play (KB-05).

**When nothing can be heard,** the dialog says why, as the description of its one button, Close: no open data, no field with numbers, or only one field with numbers and nothing to play it along.

**Before there is a compiled sound,** nothing is silent about it:

- **Play** is unavailable (`aria-disabled`) but stays in the Tab order. Its description, also shown beside it, says what is missing: "Nothing to play yet. Use "Choose what to hear" in the File menu.", or to open a file, or to apply the spec. Pressing it, or its key, says the same.
- **The chart explorer's** description says "Nothing to explore yet. Choose what to hear first." instead of the hint, and any of its movement keys, W and the query menu answer with it. When a second file is opened, the keys still explore the data that plays, and the description says so.

Such an answer is said with speech off too (§5.5), and the next press replaces it (§9.1).

### 5.16 Listening to a live stream

**Listen live** is the first control of each stream in the Streams tab, and `stream.listen` in the palette. It is a toggle button, pressed while the app core says that this stream is the one heard. One stream is heard at a time.

1. **The first press opens a setup** when the project's spec does not play that stream; the button's description says so: "Asks what to hear first." The dialog, "Listen to ws://localhost:8080", has **Value to hear** (fields with numbers), **Time** (a field that counts seconds, or "As it arrives"), **Lowest value** and **Highest value**, and **Chime for unusual values**. The app core suggests all of them from the rows received (ADR-0017 "Listen live").
2. **The focus starts on Listen live**, described by what it will do: "Plays load along t. This replaces the project's spec; Undo brings the old spec back. The project saves the stream's name and address, without any password. The data that comes is not saved." So Enter alone is enough. The range is checked only on this press.
3. **Before there is enough data** the focus is on **Cancel**, described by "Waiting for data from …". "The first data has come. You can choose what to hear now." is said once, and the focus stays. The fields are filled once; later rows change nothing in them.
4. **A project that plays a stream, opened with another address,** offers "Keep this project's sound settings", which is chosen, or "Choose again".
5. The dialog closes once listening has started, so the button it returns to is already pressed. When it cannot start, the setup is undone and the dialog stays open, with an alert: "The sound could not be made, and nothing was changed. …" **Cancel** while it starts undoes the setup too, and a sound that was made before plays again. A person who keeps the project's sound is not told of the first data.

While listening: **Play** and **Pause** act on the live sound, before its first data too, and **Stop**, like the pressed button, ends it. The connection stays open. The Stop button is unavailable then, so the focus moves to that stream's Listen live (KB-05). Loop, the speed and the export are unavailable and say so, and the chart explorer answers each key with "The explorer is not available while you listen live. Stop listening first." The plot, the table and the points say above their data "This is rain.png, not the live stream."

**The old sound comes back.** When listening ends and the spec is no longer a stream's, or when Undo then takes the stream's spec away, the spec is compiled once, so Play works. Undo while the stream is still heard adds "The live sound goes on until you stop listening."

**Changes to the spec** are not heard while listening. The first one in the Inspector or of the mode says so, once for each time of listening: "You will hear changes to the sound when you stop listening and start again." Apply in the Spec tab says the same of itself.

**Silence and a lost connection** do not end the listening. The stream's status says "No new data." or "Lost, trying again", and the app core announces both.

**Notices about the live sound** (`live_notice`) are shown below the status of the stream that is heard, as text with their code: "Notice: SNR-SPEC-049: This live spec has no window, …". The last one stays until the next one or the end of the listening. A window that cannot be played (`SNR-APP-074`) is said by the app core, as an error; any other notice is said by the page, politely and once. No button is described by the notice, so a screen reader does not read it again each time.

**Opening a project that plays a stream** never connects (ADR-0012). It says what to do, in one message with "live opened.": "It plays the live stream ws://localhost:8080. To hear it, use "Connect to a live stream…" in the command palette." A file is saved by its name alone, so its message asks for the full path again. A stream that is still connected is named with "Listen live" instead. Play's description says that the project plays a live stream. Save as and the unsaved-changes question say: "Data from the live stream … is not saved, only where it comes from."

**Choosing another sound ends the listening,** whether that sound can be made or not: the app core stops listening for the compile of any spec that is not a stream's. So while a stream is heard, the description of "Make the sound" (§5.15) goes on: "You will stop hearing the live stream." When no sound can be made, the alert says what has changed: "The sound could not be made, and you no longer hear the live stream. The spec was not changed. …"

**With several streams,** `stream.listen` ends the one that is heard, else it goes to the Streams tab; `stream.setUp` asks which. With none, both open the connect dialog.

### 5.17 Help for the focused element

F1 (`help.context`; also "Help for the focused element" in the palette) opens a dialog about the place that has the focus (KB-09, A11Y-30). In the explorer H does the same (`help.explorer`).

**What it says:** "Help: Table", then what the place is and what it is for, in a few sentences, then its keys. The keys that its control has by itself come first, then its commands with their bindings as they are now, so a remapped key is right here too. A command without a key, or whose key works only elsewhere, says "In the command palette". On the page the last line names the key for all shortcuts, "After you close this help, Shift+F1 lists all shortcuts here."; it is left out over a dialog, where Shift+F1 does nothing.

**Which place:** the nearest one around the focused element, else its region, else the app as a whole. The places are the transport, the chart explorer, the braille line, the plot, the table, the points, the spec editor, the function and the speed-up, the edge that resizes a region, the announcements, the diagnostics, the streams, the command palette and dialogs in general. Dialogs have no help of their own yet.

**The explorer's help starts with the reading mode** (§2): what to switch in each screen reader when the arrow keys do not move through the chart. The help of the plot, the workspace and the app ends with it, because then the focus may not be where the listener thinks. The hint of the explorer names the key for help as it is bound now, "Press F1 for help."; it named H before, which does nothing when the single keys are off (KB-02).

**Focus and speech:** the focus is on the dialog itself, as for the Shift+F1 list, and the text is read as any dialog's is. Nothing is announced, so speech off changes nothing. The dialog has no `aria-describedby`: F-237 suggests that NVDA would then read the text twice (INFER). [CHECK] in B07 with every screen reader: what is read when it opens, whether every line can be reached, and whether F1 pressed in browse mode or scan mode reaches the app. Escape or Close gives the focus back to where F1 was pressed; the shared cursor does not move, and a field keeps its text.

**Over a dialog** F1 opens the help on top, and Escape closes the help alone. Pressed in the help itself it changes nothing. Pressed in the key recorder it is recorded like any other key.

Help items in a menu come with the native menu bar ([09 §3](../architecture/09-desktop-app.md)).

### 5.18 Find in the focused region

Primary+F (`edit.find`; also "Find in this region" in the palette) is never silent in the main window. What it does depends on where the focus is:

| Focus | What happens |
|---|---|
| Chart explorer, or anywhere else in the Plot tab | "Find a value" (`nav.findValue`, §4.2). Afterwards the focus is where it was |
| Spec editor, or anywhere else in the Spec tab | The editor's search panel (`spec.find`, §5.9) |
| Table tab | "Find in the table", below; without data, "There are no rows to search." |
| Points tab | "Find does not work in the Points tab yet." |
| Top bar, Project, Inspector, Status | "There is nothing to search here. Find works in the Plot, Table and Spec tabs." The filter of the project tree comes with the tree (§5.7) |
| Nowhere | What the shown tab does |
| An open dialog, menu or list | Nothing. Only "Stop all audio" works there, and help in a dialog (§2) |

A refusal keeps the focus, is polite, and is spoken with speech off too, since it answers a key (§5.5).

**"Find a value"** searches the data the explorer's keys move through. When there is none (no spec, nothing compiled, a live stream), the reason is said at once instead of after a value has been typed. When another dataset is shown than the one that plays, the field's description names the one it searches: "This searches a.csv, the data that plays now." It starts with the value found last, selected: Enter alone goes on to its next point, and typing replaces it. Enter on an empty field says "Type a number first.", each time, and the focus stays in the field; the same holds for "Go to an x value" and "Value at x" with a number axis.

**"Find in the table"** (`table.find`) searches the whole table, not only the rows loaded, in the order it is sorted in ([ADR-0017 "Finding a cell"](../decisions/0017-ipc-protocol-v1.md#finding-a-cell)). The dialog has **Find**, **Look in** (all fields, or one by its heading), Cancel and Find. It starts with the last search, its text selected, also after another tab or other data was shown; a field that the data does not have becomes all fields.

- **What matches:** text and dates when the cell contains what was typed, ignoring case; numbers when the whole value is the number typed, as the locale writes it, with the six decimals the table shows; decimals and very large whole numbers in every digit (B04-T09); "yes", "no" and "no value" the cells that say so. A cell that names what it does not show, such as "list, not shown", is not found. Row numbers and provenance are not searched. The field's description gives the main rules.
- **Where it starts:** after the focused cell. From a column heading it starts at the top; from elsewhere in the tab at the cursor's row if that is loaded, else at the top. It goes on from the other end.
- **Found:** the dialog closes and the focus goes to the cell, which the screen reader reads. Then "Match 3 of 37." is said, politely, with "from the top again" or "from the end again" after going around. The range of rows is not said as well. The cell's row becomes the cursor, as with the arrows.
- **Nothing found:** the dialog stays, the focus stays where it is, and an alert in it says "No cell in temperature (°C) matches 28.", again for each press. So do an empty field, a text over 256 characters and a table that could not be searched.
- **Escape or Cancel** gives the focus back to where the dialog was opened from, and drops a search that is running.
- **F3 and Shift+F3** go to the next and the previous match without the dialog, from where the focus is, or from where a move that is still loading goes. Before any search F3 opens the dialog. When nothing matches, or the focused cell is the only match, that is said and the focus stays; as the answers to a key they are spoken with speech off too.
- **One search at a time:** a press while one is running does nothing; opening the dialog drops a search by F3. Sorting the table, or showing other data, drops it too, since its answer is a place in the old order. After a second the dialog says "Searching…" (INFER). An answer that comes after the person has left the table moves nothing.

[CHECK] in B07: that the old cell is not read before the found one, since the closing dialog gives the focus back to it for a moment, and that no screen reader takes F3.

### 5.19 Profiles (B05-T10)

`app.profiles` ("Profiles", palette, no default key) and the button **Profiles…** in Preferences open one dialog. From Preferences it opens over it, and the focus returns to the button. Designed by the Lane U session and approved by the coordinator, 2026-12-27.

- **Profile** is a select, with the focus at the start: "None", the presets with "(preset)", then the listener's own. A choice counts on Enter, not while the arrows move, since it changes the sound and may turn speech off. An option that does so has the description "Turns speech off". The spec is compiled once after a choice that changes the sound; while a live stream is heard, that waits.
- **What it sets** has one line for each value. Where the listener's own toggle, the project or its spec holds instead, the line says so, and **Use the profile's choices** (`mod.reset`) takes the toggles back.
- **Make my own copy** is there for a preset and for "None". The copy is in use at once, with the focus on its name.
- **Its settings**, for a profile of one's own: name, instrument, marks, pitch range, rate, the order of the announcement parts (Move up and Move down, or the drag handle), and the fields it always flips, each with a button to stop that. Each change is saved at once and said once, with the profile's name.
- **Import…** and **Export…** use the system's dialogs. An imported profile is not used until it is chosen. A file name without ".json" is refused: an ending added by the app could name a file that the system did not ask about.
- **Never silent (`SNR-APP-094`; INFER, OD-30).** A profile, or the reset to its choices, that would leave speech, sound and braille all off is refused, and the refusal says what to do first. A project cannot be refused: speech stays on, and a notice says so.

**The flip (SDR-15).** The Inspector's Automatic, Positive and Negative are for one spec, and Undo works on them. The switch below them, "Always flip “temp” for me", is kept in the listener's profile, for every field with that name in every project; the text beside it says so. P in the chart explorer and "Flip polarity of the current series" in the palette do the same for the current series. A profile's flip also reverses a direction that the spec states, so the text under the choice says what sounds, and why. The first flip without a profile of one's own makes one and uses it; one sentence says both. A flip compiles the spec, which would end live listening, so it is refused while a stream is heard.

### 5.20 Sending to other programs (C04-T09b)

`output.send`, "Send to other programs…" in the palette, opens a dialog; `output.stop`, "Stop sending", ends every output. Neither has a default key.

1. **The dialog says first** what is sent, that nothing is kept for the next time, and that the volume in SONARITHM does not reach the other program: "Turn that one down first." (HS-02, HS-03).
2. **MIDI** has the ports of this computer in a select, "Look for ports again" and "Start sending MIDI". The ports are looked for as the dialog opens. If the devices have changed since, nothing is opened, and the reason is with the select, which has the focus.
3. **OSC** has a field for an address and a port, empty at first, and "Continue". Then a question (`alertdialog`) names the address, and says "over the network" for every one that is not this computer. Without a sound it adds "Nothing plays yet. The next sound you make is sent there." The focus is on **Cancel**, so Enter opens nothing; only "Start sending" does (ADR-0012). An address that is refused, by SONARITHM or by the system, leads back to the field with the reason.
4. **After a start** the dialog closes and "OSC output started." or "MIDI output started." is said. Opened again, it names what is being sent to, with "Stop sending OSC" or "Stop sending MIDI"; after it the focus is on the first control that takes its place (KB-05).

**While an output is open** the first line of the Status region says so, also with sonification off: "Sending notes as OSC over the network." Beside it is "Stop sending"; after it the region has the focus. The line does not say where to. During live listening it adds "Not while you listen live.", since a live stream is not sent.

**An output that ends by itself** is said once by the app core, as an error: "MIDI output stopped, because its device does not answer.", or "OSC output stopped, because this is other data than before." when the consent does not cover what would be sent.

## 6. Where am I

W speaks a full orientation report regardless of the verbosity setting (A11Y-07). It reports position, level and neighbours:

> Weather 2026, Temperature, series 1 of 3; July, segment 7 of 12; 14 July, point 195 of 365: 28.7 degrees Celsius. Previous 27.9, next 28.1. No selection. Stopped. Analysis mode; speech and sonification on.

The visual equivalent is the breadcrumb above the plot and the persistent cursor readout. On a braille display the review line shows the same path in compact form.

**Dates are dates wherever the place is shown or said:** in the breadcrumb, the explorer's surface, the braille line, the answers of §7, and the plot's axis and shown range, which is also said after a zoom. The number behind a date (days, or seconds, since 1970) is never shown. A year is written without a thousands separator. A short announcement leaves the year of a date out, except outside the years -9999 to 9999, where the year is what is odd about it (B04-T09, INFER): "Jan 1, 10000". Beyond the year 999,999, where the calendar data end, the year is said apart: "July 11, year 5,881,580". Where a text cannot be made for whatever reason, "This place cannot be put into words." is said and stands on the braille line; an answer and an alarm say so in their own words. On an x axis of dates, "Go to x" (G) and "Value at x" take a date such as 2026-01-31, or 2026-01-31 14:30 where x has a time; anything else is refused in the field and nothing moves.

## 7. Query commands

Q opens a query menu (a React Aria `Menu`; type-ahead works). Answers are announced, written to the log, and do not move the cursor unless the item says so. The scope is the selection if one exists, otherwise the series containing the cursor; the first menu item shows and changes the scope (A11Y-22).

| Item | Answer format (example) |
|---|---|
| Summary | L1/L2 summary: "Temperature: 365 points, 1 Jan to 31 Dec 2026, range 3.1 to 28.7 °C, mean 15.2 °C." |
| Minimum / Maximum | "Maximum of Temperature: 28.7 °C on 14 Jul." (menu item offers "Go to") |
| Mean | "Mean of Temperature, 365 points: 15.2 °C." |
| Median | "Median of Temperature, 365 points: 15.6 °C." |
| Mode | Reported only for discrete or binned data; otherwise "Not meaningful for continuous values." |
| Standard deviation | "Standard deviation of Temperature: 6.9 °C." |
| Sum, Count | "Sum of Rainfall: 812 mm." / "Count: 365 points (2 missing)." |
| Range | "Range of Temperature: 3.1 to 28.7 °C, span 25.6 °C." and the x range |
| Value at x | Opens the go-to field; answers "On 3 Mar: 9.4 °C" and offers to move there |

**As built (B03-T09, C05-T06).** The menu has Summary first, then two named groups, which screen readers announce as groups: "Values" (Minimum, Maximum, Range, Value at x…), answered on the plot as the explorer keys move, and "Statistics" (Mean, Median, Mode, Standard deviation, Sum, Count), computed from the table. Each statistic sends `nav_query` with its tag (`mean` … `standardDeviation` … `count`). Mode stays enabled for continuous data, and its answer says why it has no value. Type-ahead takes several letters: "med" reaches Median.

**No question ends in silence.** Each item is answered at every level of the chart, the dataset, axes and filters included: with the cursor outside a series, about the series it was last in, else the first one the filters keep. A question that has no answer says a short reason ("No values", "Not found", "Every series is filtered out"), as a response that is spoken in terse mode too. A move that goes nowhere stays as in §9.1: in terse mode its earcon says enough.

*As built (C05-T06), the app core's answers:*
- **Scope:** every row the series plays (after its track's filter). With no series of the explorer's own, or one the filters took out, it is the first series the filters keep.
- **Mode:** it is answered for nominal and ordinal fields only, by the type the spec declares for the field (`data.fields`), else the data's own. A quantitative, temporal or untyped field gives "not meaningful for continuous values", counts and bins included. Discrete values that never repeat give "no value repeats". At most three tied values are named, then "and N other values".
- **Standard deviation:** fewer than two values gives "needs at least two values". Of dates or instants, it is a duration ("14 days").
- **Sum:** of dates, instants or temperatures in °C or °F, it gives "not meaningful, these values do not add up". A result too large to compute says so.
- **Count:** with every row missing, it reads "Count of Temperature: no values (365 missing)".
- **Estimates:** answers over estimates add "N of them estimated".

Statistics are computed by ECHOMETRIC from the data, never phrased by a language model; L3 trend phrasing appears only from verified facts ([engine catalogue](../product/engines.md); A11Y-02). Natural-language Q&A is a Stage D option (D04).

## 8. Announcement composition

### 8.1 Parts and order

An announcement is composed from parts. Users choose verbosity and reorder parts in Preferences (A11Y-12).

| Part | Example | Notes |
|---|---|---|
| Value | "28.7 °C" | Always with unit |
| X | "14 Jul" | Label, date or category |
| Series | "Temperature" | Omitted when unchanged since the last announcement, because redundant near-identical utterances slowed users (Zong et al. 2022) |
| Position | "195 of 365" | — |
| Level | "segment" | Spoken on level change |
| Tags | "global maximum" | Insights and landmarks at this node |
| Provenance | "estimated" | **Mandatory** when the value is an estimate; can be moved but not removed ([architecture P6](../architecture/01-overview.md)) |
| Selection | "selected" | — |
| Hint | "Press Down to explore points" | Verbose only, first visit to a node type only |

Default order. Terse: value, x, tags, provenance. Verbose: series, x, value, position, tags, provenance, hint. B03 puts the level part first in both, so a level change, or the segment a step enters, is heard before the value. The name of a node that is not a point (a series, an axis, a filter) always leads. In B03 the parts are joined with a full stop and a space (`announce-join`), so speech pauses between them.

Speech text uses spoken unit names from the unit table ("°C" → "degrees Celsius" in verbose, "degrees C" in terse; "dB" → "decibels"); symbols stay in visual text and braille (DL-P12). Numbers use the user's locale.

### 8.2 Templates

Example dataset: Weather 2026, series Temperature (°C), Humidity (%), Pressure (hPa). Spoken forms are shown with symbols for readability.

| Event | Terse | Verbose |
|---|---|---|
| Point | "28.7 °C, 14 Jul. Maximum." | "Temperature, 14 July 2026: 28.7 °C. Point 195 of 365. Global maximum." |
| Point, estimated (Stage C) | "21.4 °C, 12 Mar. Estimated." | "Temperature, 12 March: 21.4 °C, estimated from a chart image, confidence 0.82. Point 71 of 365." |
| Segment, estimated (Stage C) | "March, 31 points, 4.1 to 12.6 °C. Estimated." | "Segment 3 of 12: March 2026, 31 points. Range 4.1 to 12.6 °C. 31 of 31 points estimated from a chart image, median confidence 0.82." |
| Series, estimated (Stage C) | "Temperature, 365 points, 3.1 to 28.7 °C. Estimated." (some points only: "Partly estimated.") | "Series 1 of 3: Temperature, degrees Celsius. 365 points … 365 of 365 points estimated from a chart image, median confidence 0.82. Lowest confidence around 12 March, median 0.41." |
| Segment | "July, 31 points, 24.9 to 28.7 °C." | "Segment 7 of 12: July 2026, 31 points. Range 24.9 to 28.7 °C, mean 26.8 °C." |
| Series | "Temperature, 365 points, 3.1 to 28.7 °C." | "Series 1 of 3: Temperature, degrees Celsius. 365 points, 1 January to 31 December 2026. Range 3.1 to 28.7 °C, mean 15.2 °C. Press Down to explore, Space to play." |
| Lateral move | "Humidity: 61 %, 14 Jul." | "Series 2 of 3, Humidity, 14 July 2026: 61 %." |
| Lateral, nearest x | "Pressure: 1012 hPa, nearest 13 Jul." | "Series 3 of 3, Pressure: no value on 14 July; nearest 13 July, 1012 hectopascals." |
| Boundary | Earcon, then "Last." | Earcon, then "Last point of Temperature. Nothing further to the right." |
| Insight | "Insight: maximum, 28.7 °C, 14 Jul." | "Insight 2 of 6, extrema: global maximum of Temperature, 28.7 °C on 14 July 2026. Press Enter to go to the point." |
| Stream event (Monitoring) | "CPU load above 90 %, 14:02:11." | "Stream CPU load crossed the upper threshold of 90 % at 14:02:11; now 93 %. 3 threshold events in the last minute." |
| Pause during playback | "Paused. 26.3 °C, 2 Aug." | "Paused at 2 August 2026: 26.3 °C. Point 214 of 365." (A11Y-09) |
| Invalid action | Earcon, then "No other series." | Earcon, then "Not available: this dataset has one series." |
| Mode change | "Presentation mode." | "Presentation mode. Pitch is quantized to a scale; values are approximate." when the spec sets `music.quantize` (SDR-10), otherwise "Presentation mode. Musical settings may change how values sound."; "Analysis mode. Pitch is continuous, for reading exact values."; "Monitoring mode. For background awareness of live data." (B05-T06; the log always keeps the verbose form) |
| Query answer | "Mean 15.2 °C." | "Mean of Temperature, 365 points: 15.2 °C." |

The estimate wording is always the Provenance part, never a prefix on the value, so a listener can move it but not lose it (§8.1, A11Y-12); an earlier draft of the point example began with "About". A series or segment of estimates says so too (C02-T09): terse "estimated" or "partly estimated", verbose the count, the source and the median confidence, and for a series the stretch where confidence is lowest relative to the series (no absolute cut-off, OD-07).

## 9. Announcement queue and sequencing

### 9.1 Classes and policy

| Class | Examples | Priority | Policy |
|---|---|---|---|
| Navigation | Point, segment, series, lateral moves | High | A new navigation announcement supersedes any pending or speaking navigation announcement. Only the latest position is spoken (A11Y-17). |
| Response | Where am I, query answers, repeat, legend | High | Spoken after the current cue; superseded by the next user command. |
| Status | Mode and modality changes, export finished, errors | Normal | Queued after the current announcement; not superseded by navigation. Errors are never dropped. |
| Stream | Thresholds, anomalies, connect and disconnect | Low | Rate-limited and coalesced: proposal at most one per stream every 5 s, with a summary ("3 threshold events in 10 seconds"); dropped if older than 10 s. Pause, stop and hide are always available (A11Y-16). |
| Earcon text | Boundary, invalid action | Follows its earcon | Spoken in verbose; in terse the earcon alone is played and the text goes to the log (per-earcon override in Preferences). |

**Alarms (E-ALARM; 2026-12-26, INFER, approved by the coordinator).** A configured alarm of a live stream is said as "Alarm: outlier. humidity. 95 percent. estimated": what happened, the series, and the value with its unit and, for an estimate, its qualifier. Its text is assertive and is spoken during playback.

1. **Once.** An alarm is spoken after its `E-ALARM` has sounded (600 ms; cue, then speech), or at once if it was first found when the playhead had passed it. The same alarm in a later window of the stream is not said again. One whose row has already left a short window is still said. Alarms from before playback started are not said.
2. **A condition can stay on.** A condition is one detector on one series. Its first alarm is spoken. While it stays on, each alarm within 10 s of the one before, the next ones are written to the log with their full text and are not spoken; `E-ALARM` still sounds for each. After 10 s without one, the next is spoken again. An alarm that could not be spoken, because self-voicing failed, does not count: the next one is spoken.
3. **Always.** Speech off, a hidden or paused stream and an excluded series change none of this. Several conditions that start together are each spoken; no other text replaces one.
4. **Only clear outliers (2026-12-27, F-320, INFER, approved by the coordinator).** An outlier is an alarm from a robust z-score of 5. The `outliers` detector itself names values from 3.5: one in between is heard as the calm cue (`E-STREAM` on notes, `E-LANDMARK` on a glide or audified data) and is not said. In plain noise at 5 rows a second no false alarm came in two hours, where from 3.5 there would be about 50 an hour; a spike of 6 standard deviations is then an alarm within 3 s in about 75 % of cases instead of more than 95 %. An alarm can come late: a spike near the threshold may play the calm cue first and be said seconds later, when the window has moved on, and on a line that is still but for the spikes, a second spike less than three times as high as the first is found, and said, only when the first has left the window (known limits, ADR-0031).

Both times are the stream values above, not validated. R repeats the last announcement, so after a position text it repeats the position, not the alarm.

Every announcement, whatever its class, is written to the announcement history with a timestamp and a link to its data node. The log is the text equivalent for Deaf and hard-of-hearing users and the review tool for everyone (A11Y-24).

**History of live updates (#502, 2026-11-28).** Announcements the UI makes itself (the palette's result count, the plot's shown range, the table's window and sort, the GPU notice, the spec editor's messages) are written to the history too, through the same announcer. An announcement that updates on every keystroke has a *live kind*: the palette's result count, the plot's shown range (each zoom or pan step) and the table's window (each page). Consecutive announcements of the same live kind replace the previous history entry instead of adding one, so the history keeps the one last heard and is not flooded: typing five characters in the palette leaves one count. Every announcement is still spoken; only the intermediate values of one live update leave the history, never anything else. An entry of another kind in between (a sort, an app-core announcement) ends the run, and everything without a live kind is kept, even when it repeats.

The announcer delivers through the user's screen reader by default (A11Y-19), using the platform mechanism chosen in [08](../architecture/08-interaction-and-accessibility.md): UIA notifications on Windows, `announcementRequested` on macOS, live regions on Linux (A11Y-17). Two platform facts constrain the design ([notes 03 §4](../research/notes/03-accessibility-hci.md)): VoiceOver is reported to sometimes skip queued announcements, and macOS gives no completion callback. Sequencing therefore cannot wait for speech to finish; it uses estimated durations and supersession instead. The exact UIA `NotificationProcessing` semantics were not verified in the research [CHECK].

### 9.2 Speech and tones

1. **Cue, then speech.** On each step the point cue starts first (key press to cue onset within the 50 ms p95 budget, [architecture §7](../architecture/01-overview.md)), and the announcement follows the cue. They are sequenced, not overlapped (A11Y-20; [architecture §6.2](../architecture/01-overview.md)).
2. **Key repeat.** While an arrow key auto-repeats, only cues play; the position is announced when the key is released (proposal).
3. **During playback** the cursor follows the playhead silently. Landmarks crossed during playback play the landmark earcon and are logged, not spoken. On pause, the current value is announced (A11Y-09). Status and stream messages wait for the pause, or until nothing sounds: a live stream that waits for its first data, or has run dry (INFER, 2026-12-26). Errors and alarms never wait. Nor does a message about the live sound itself, which nobody would hear otherwise while it plays: that many values are outside the range that is heard, at most once for each end, track and listening, and that some were not played, once for a listening. They are polite, interrupt nothing, and the sound is ducked under them (INFER, 2026-12-26).
4. **Responses during playback.** A user command that speaks (W, R, Q) pauses playback by default; "duck instead of pause" is a preference. When ducking, sonification sits about 20 dB below speech (A11Y-20). One exception (INFER, 2026-12-27): the answer of `transport.level` is said over the sound, which neither pauses nor ducks, because it is about the sound that plays and the UI cannot duck. A later version asks the app core, which can.
5. **Texts of the UI for after the sound** (the tutorial's, B07-T01) go through the app core's queue and wait until nothing sounds. The UI's other texts are still said at once, also during playback, and the sound is not ducked under them ([ADR-0017 "Announcements from the UI"](../decisions/0017-ipc-protocol-v1.md#announcements-from-the-ui) says what has to come first).
6. **Self-voicing.** With optional self-voicing, SONARITHM controls both streams and enforces the same order directly.

## 10. Braille

With braille on, the review line (A11Y-21) shows the cursor's value, unit, x and position in compact form, sized to the user's cell count; Shift+B switches to a sparkline of the current segment using MAIDR-style 8-dot encodings ([notes 03 §1](../research/notes/03-accessibility-hci.md)). The line is persistent rather than a flash message, because MAIDR participants valued persistent review. Routing keys are covered in section 14.

**As built (B03-T10, Rust side).** AUDAXIS's `braille` module builds both lines; the app core sends the line with every `cursor` event ([ADR-0017](../decisions/0017-ipc-protocol-v1.md) "Braille"). The review line is the composer's parts in symbol form, in the listener's terse order with the position added, joined by spaces. The cell count is a setting (`settings.braille.cells`), because a web page cannot read it: without one nothing is fitted and the screen reader pans; with one, the value and its provenance qualifier are always kept (an estimate is never shown as exact, A11Y-02), the other parts are added in order while they fit, and a trailing "…", whose cell is kept back, marks parts left out. No part is cut, so no number is shortened, and the value and its qualifier are kept whole even on a display shorter than they are. The sparkline uses MAIDR's four heights (dots 7–8, 3–6, 2–5 and 1–4), from the segment's smallest to its largest value in four equal bands, a blank cell for a missing value, and a window around the cursor when the segment is longer than the display. Widths count characters, which is exact for computer (8-dot) braille; a contracted table can shorten text further, to be checked on a display in B07 (HP-10). A routing-key move is not announced, as for the table (INFER, OD-30).

**As built (B03-T10, desktop).** With braille on, the Plot tab shows the braille line under the chart explorer: a read-only text field named "Braille line" or "Braille sparkline", described by what it holds, which the screen reader shows on the display while the field has the focus. The caret sits on the cursor's cell. The field never takes the focus by itself. A routing key sets the caret through the accessibility API with no key event, so the field watches `selectionchange` and sends that cell as `braille_route`. B (`mod.braille`) turns braille output on or off like the other toggles (`modality_toggle`: the app core saves the choice over the profile and says it); Shift+B (`mod.brailleMode`) saves the mode in the settings (`settings.braille.mode`, a device setting) and says it. Preferences › Braille holds the cell count, empty by default.

## 11. Earcon catalogue

Earcons mark structure and events; they are designed to be distinct from data tones (A11Y-08). Acoustic descriptions are proposals; assets are produced in B03 under the rules in [sound design §8](sound-design.md). Every earcon has a text equivalent, written to the log and spoken according to section 9.1 (A11Y-08, A11Y-24).

| ID | Meaning | Acoustic description (proposal) | Text equivalent | Default |
|---|---|---|---|---|
| `E-BOUNDARY` | Edge of the structure in the direction moved | Dull low "bonk": about 60 ms of band-limited noise centred near 250 Hz, fast decay. Noise-based so it cannot be mistaken for a data tone (Chart Reader's boundary earcon is the precedent) | "First", "Last", "Top level", "No lower level" | On |
| `E-INVALID` | Command not available here | Soft "drip": two short pitched blips falling a minor third, about 40 ms each, below data level (Chart Reader's invalid-action earcon is the precedent) | "Not available: <reason>" | On |
| `E-LANDMARK` | Arrived at, or crossed, an insight, landmark or annotation | Bell-like inharmonic ping, about 120 ms, decaying | "Insight: <name>" | On |
| `E-THRESHOLD` | Crossed a user threshold or a y gridline | Wood-block "tock", about 30 ms, mid register | "Crossed <value> <unit>" | On for user thresholds; off for gridlines |
| `E-MODE` | Mode or modality change | Two-note dyad, about 60 ms per note: rising for on or enter, falling for off or exit | "Speech on", "Sonification off" and so on; "Analysis mode.", "Presentation mode.", "Monitoring mode." (§8.2 has the verbose forms) | On |
| `E-STREAM` | Stream event: anomaly, threshold, connect, disconnect | Soft chime whose brightness scales with event class; never urgent | "<Stream>: <event>" | On in Monitoring |
| `E-ALARM` | User-configured true alarm only | Repeating pulsed pattern designed for urgency following Edworthy et al. 1991 (SDR-35) | "Alarm: <condition>" | Off; exists only when the user configures an alarm |
| `E-LEVEL` | Moved into a child level or out to the parent | Very short up or down glide, about 50 ms | None (the level is in the announcement) | Off (optional) |
| `E-GAP` | The cursor is on a missing value (`data.missing: "earcon"`, 03 §5) | Two soft noise taps 60 ms apart, low-passed near 3 kHz, about 70 ms in all (proposal, B03) | "No value" | On when the spec asks for it |

B03 (B03-T06) builds this set in the render engine (`EarconSound`; live with `Command::Earcon`) and lists it in AUDAXIS (`earcons::CATALOGUE`) with each text equivalent from the message catalogue. The frequencies and lengths are proposals until the listening check (HP-11).

**Function cues (C03-T04, [RFC-0007](../rfcs/0007-function-cues-and-audification.md), [ADR-0029](../decisions/0029-function-cues-and-audification.md); A11Y-28).** CURVASONA's `curvasona.cues` track plays these during playback of a function with `analysis.detect: ["critical-points"]`. Extrema, inflections, holes and jumps play `E-LANDMARK`. Cues closer than 150 ms merge into the highest-priority kind (asymptote, undefined, off-screen, zero, landmark), and the cue log names every feature. Sounds and timings are proposals (INFER) until the listening check (HP-21).

| ID | Meaning | Acoustic description (proposal) | Text equivalent | Default |
|---|---|---|---|---|
| `E-ZERO` | A function crosses or touches zero | Dry inharmonic tick, about 40 ms: partials at 700, 1932 and 3780 Hz (a struck bar), fast decay; every partial below 4 kHz | "Zero" | On with `critical-points` |
| `E-ASYMPTOTE` | A vertical asymptote: the glide breaks here | Band-passed noise near 1 kHz swelling in over 60 ms, about 120 ms in all ("whoosh") | "Vertical asymptote" | On with `critical-points` |
| `E-UNDEFINED` | An undefined span starts | Low-passed noise near 200 Hz with a soft 20 ms attack, about 100 ms: a dull hush | "Undefined" | On with `critical-points` |
| `E-OFFSCREEN` | The function leaves the y-window (an explicit pitch `scale.domain`) | Two taps of band-passed noise near 2 kHz, 30 ms apart, about 80 ms in all | "Off screen above" / "below" | On with `critical-points` and a window |

As built, the RFC's upward noise sweep for `E-ASYMPTOTE` is a swell of band-passed noise, because the render engine's noise filter is fixed per earcon; the listening check decides whether a swept filter is worth adding. `E-OFFSCREEN`'s taps are band-passed near 2 kHz rather than high-passed above 1.5 kHz: high-passed white noise put 88 % of its energy above 4 kHz, against ED-06 (test `ed_06_function_cue_earcons_keep_their_energy_below_4_khz`).

Reserved for the C02 experiment: `E-ESTIMATE` (low-confidence region).

## 12. Conflict analysis

### 12.1 Assistive-technology keys never bound by default

| AT | Reserved keys | Notes for the explorer |
|---|---|---|
| NVDA | NVDA key (Insert; CapsLock if enabled) with anything; Ctrl alone stops speech; Shift alone pauses speech; numpad review keys (desktop layout); single-letter quick navigation in browse mode; Ctrl+Alt+arrows (table navigation) | Explorer keys need focus mode. Escape may switch focus mode back to browse mode in some configurations [CHECK]. |
| JAWS | JAWS key (Insert or CapsLock) with anything; virtual-cursor quick keys in browse mode; Ctrl+Alt+arrows (table navigation) | Explorer keys need forms mode (auto forms mode). |
| Narrator | Narrator key (CapsLock or Insert) with anything; scan mode (Narrator+Space) captures arrows and letters; Ctrl+Win+Enter toggles Narrator | Scan mode must be off in the explorer; automatic behaviour [CHECK]. |
| VoiceOver | VO keys (Ctrl+Option, or CapsLock if set) with anything; Quick Nav (Left+Right together) captures arrows; single-key Quick Nav letters when enabled; Cmd+F5 toggles VoiceOver | Quick Nav must be off in the explorer. Option and Option+Shift arrows (Jump) are not VO keys. |
| Orca | Orca key (Insert on desktop layout, CapsLock on laptop layout) with anything; browse-mode structural navigation letters; flat review on the numpad (desktop layout) | Explorer keys need focus mode. |

### 12.2 SONARITHM bindings against screen readers

| Binding (scope) | NVDA | JAWS | Narrator | VoiceOver | Orca | Mitigation |
|---|---|---|---|---|---|---|
| Arrows, Home/End, PageUp/PageDown, letters, Space (explorer) | Passed in focus mode; captured in browse mode | Passed in forms mode; captured by the virtual cursor | Captured in scan mode | Captured when Quick Nav is on | Passed in focus mode | Explorer role triggers automatic focus/forms mode where supported; help explains manual switching; verified in A02 and B07 |
| Shift+letter (explorer) | Shift alone pauses speech; the chord passes in focus mode | Passes in forms mode | As above | Passes | Passes | Counted as single-character shortcuts under KB-02 |
| Jump+arrows (explorer) | Ctrl+arrows: paragraph navigation in browse mode only | Same | Scan mode only | Option+arrows: not VO keys | Browse mode only | Same as above |
| Escape (explorer) | May leave focus mode [CHECK] | Usually passed in forms mode [CHECK] | — | Passed | — | Stop also on Ctrl+Period and toolbar |
| F6, Shift+F6, F1, Shift+F1 | No default conflict known | No default conflict known (JAWS help is Insert+F1) | No default conflict known | No default conflict known; Fn may be needed | No default conflict known | — |
| F3, Shift+F3 (table) | [CHECK] | [CHECK] | [CHECK] | [CHECK], also Cmd+G and Shift+Cmd+G | [CHECK] | "Find the next match" in the palette |
| Ctrl+Shift+Space, Ctrl+Period, Ctrl+Shift+C/H/P | No default conflict known | No default conflict known [CHECK] | No default conflict known | Cmd variants [CHECK] | No default conflict known | Verified in B03 |

"No default conflict known" means no conflict was found in the research or the AT's well-known defaults; it is not a test result. B07 runs the full matrix ([conformance plan](accessibility-conformance-plan.md)).

### 12.3 Operating system, webview and input methods

| Source | Reserved | Consequence |
|---|---|---|
| Windows | Win+anything; Alt+Tab; Alt+F4; Alt+Space (window menu); Ctrl+Esc; Ctrl+Shift+Esc; Magnifier Win+Plus/Minus and Ctrl+Alt+arrows (panning) | None bound |
| macOS | Cmd+Space; Ctrl+Space and Ctrl+Option+Space (input sources); Ctrl+arrows (Mission Control, Spaces); Cmd+Tab; Cmd+H, Cmd+M, Cmd+Q; Cmd+Shift+3/4/5 (screenshots); Cmd+Shift+Q (log out); Option+Cmd+8/=/− (Zoom); Ctrl+F2/F3 (keyboard navigation) | Jump is Option on macOS; none of these bound |
| Linux desktops | Super+anything; Ctrl+Alt+arrows (workspace switching on some desktops); Super+Alt+S (screen reader toggle in GNOME) | None bound |
| WebView2 | Browser accelerator keys are enabled by default: reload (F5, Ctrl+R), print (Ctrl+P), find (Ctrl+F), caret browsing (F7), developer tools (F12, Ctrl+Shift+I), history (Alt+Left/Right), zoom (Ctrl+Plus/Minus) | The app disables browser accelerators and re-implements zoom and find. B01-T03: WebView2's `AreBrowserAcceleratorKeysEnabled` is off, read back by the Windows CI smoke test ([ADR-0025](../decisions/0025-unsafe-register-desktop-host.md)); a page-level guard (`apps/desktop/src/keyboard/accelerators.ts`) stops the default action of the same keys in every webview and leaves the event to app commands ([09 §4](../architecture/09-desktop-app.md#4-security-model)). |
| Input methods | Ctrl+Space and Win+Space (IME switching); Alt+Shift or Ctrl+Shift alone (layout switching, if configured); Shift alone (IME mode) | No Ctrl+Space bindings; text fields keep IME behaviour |
| Keyboard layouts | AltGr is Ctrl+Alt on Windows; AZERTY digits need Shift; brackets need AltGr on several layouts | No Ctrl+Alt+letter, no digit or bracket defaults for essential commands (KB-04, KB-08) |

## 13. Remapping and disabling (A11Y-06)

1. **Commands.** Every action has a stable command ID, a name, a description, a scope and default bindings per platform. Commands stay reachable from menus and the palette whatever their binding.
2. **Storage.** Bindings live in the user profile (`keymap` section, owned by `sonarithm-app`). Users can export, import and reset them per command or in full.
3. **Group switch.** Preferences › Keyboard › "Single-key commands in the chart explorer" (on by default; focus scoping already satisfies WCAG 2.1.4). Turning it off unbinds every single-character binding (letters, Shift+letters, punctuation), leaving menus, the palette and any user-assigned chords. Arrows, Home/End, PageUp/PageDown, Space and Escape are not character keys and stay.
4. **Alternative chord set (proposal for B07).** An option to give each explorer letter command a Primary+Shift+letter chord when single keys are off, skipping letters that collide with global commands.
5. **Recorder.** The keymap editor (a React Aria `Table`) records a combination on key-down and asks for confirmation. It refuses reserved combinations (rule 6), warns about conflicts in the same scope and about shadowing a global command, and names the screen reader a combination would collide with.
6. **Reserved, never bindable.** Tab, Shift+Tab, F6, Shift+F6, Escape (as dismiss), any combination with Insert or CapsLock, Ctrl+Option on macOS, Win and Super combinations, Alt+F4, Alt+Space, Cmd+Q.
7. **Display.** Menus, tooltips, the palette and the keyboard reference always show the current binding, never the default.
8. **Layouts.** Letter bindings match the produced character; punctuation and digits match the physical key and show the localised label (KB-08).
9. **Presets.** "Default" and "No single-key commands". More presets only with evidence from B07.
10. **Change control.** A change to a default binding needs a finding in the [findings log](../research-paper/findings-log.md) and a row in this document's change log.
11. **Projects never set keys (B03-T09; ADR-0020, amended 2026-11-28).** A shared project file must never rebind a screen-reader user's keys, so the keymap skips the project-profile layer. Opening a project whose profile sets keys ignores them, applies the rest of that profile, and says once, in a notice that lists no bindings, that the project's key bindings were ignored (`SNR-APP-092`). This is the only exception to ADR-0020's layer order: any other preference that needs one needs its own amendment. A user profile may set keys other than reserved ones: the listener chooses to activate it, while a project arrives with a file. Reserved combinations (§13 rule 6) are never bindable from any layer: saving or importing a profile that binds one is refused (`SNR-APP-091`), and a binding edited into a settings or profile file by hand is dropped from the effective keymap.

## 14. Discrete-step input beyond the keyboard (A11Y-27)

Navigation is built on discrete commands (`nav.move(verb, direction)`), not on continuous pointer positions, so any input that can issue a step can drive it (Data Navigator; [notes 03 §2](../research/notes/03-accessibility-hci.md)).

| Input | Mapping (proposal) | Status |
|---|---|---|
| Braille display | The screen reader handles panning. With braille on, the review line is exposed as a read-only text field; a routing-key press moves the caret, and the caret position maps to the point under that cell in sparkline mode, or to the value field in review mode. | B03; behaviour per screen reader [CHECK] |
| Switch access | OS switch control (for example macOS Switch Control) issues the same key commands. A proposed in-app "explorer action ring" lets one or two switches cycle through Next, Previous, In, Out, Lateral, Play/Pause and Where am I, and select. | Proposal for B07 co-design |
| Gamepad | Gamepad API: D-pad Left/Right = spatial step, Up/Down = local out/in; shoulder buttons = lateral; triggers = jump ±10 %; A = play/pause; B = stop; X = where am I; Y = repeat; Start = query menu. DIXTRAL used keyboard and gamepad navigation in a small study. | Proposal; Gamepad API availability per webview [CHECK] |
| Voice control | OS voice control (Windows Voice Access, macOS Voice Control) can press keys and activate named controls; every command has a visible name in menus and the palette. | Supported by KB-01 |
| Pointer | Clicking a point moves the cursor there (B04-T06). A drag across the plot zooms to that range; the Plot view toolbar (Zoom in, Zoom out, Reset zoom, Pan left, Pan right) and the commands `view.zoomIn` (Ctrl+Plus), `view.zoomOut` (Ctrl+Minus), `view.zoomReset` (Ctrl+0), `view.panLeft` and `view.panRight` (palette) are its single-pointer and keyboard alternatives. There is no drag scrubbing: a click moves the cursor, and the table and the explorer step it (A11Y-26). | B04-T07 |

**Braille field: review or route (#513 review, 2026-11-28).** In the braille field, the arrow keys, Home and End review the line: they move the caret to read it and never move the cursor. A caret change within 150 ms of one of those keys going down is review and sends nothing. Any other caret change, which is how a screen reader passes on a routing-key press, routes: it sends the cell under the caret as `braille_route`. A routing press on the cell the caret is already on changes nothing, so Enter in the field routes to the caret's cell. With no line (braille off, or the cursor on nothing) the field stays in the accessibility tree, empty, marked unavailable and out of the Tab order, so focus returned to it never falls to the page; it reads as "Braille line, off" and follows the modality however it changes (B, the palette, Preferences › Braille). TODO(verify) with a real braille display and NVDA, JAWS and VoiceOver (B07, HP-10): that routing keys arrive as caret changes with no arrow key, that 150 ms separates them, and that Enter is what a routing press on the caret's own cell needs.

## 15. Validation

- **A02 spike (5):** NVDA, VoiceOver and Orca walkthrough of React Aria Tree, Slider and Toolbar in a Tauri window ([roadmap](../planning/roadmap.md)); add the explorer role and Escape behaviour as [CHECK] items.
- **B03:** automated tests for scoping, the group switch, remapping, supersession and sequencing; scripted tasks (find max, compare series, read value at x) with NVDA, JAWS, VoiceOver and Orca (B03 exit criteria).
- **B07:** co-design round 1 tests the keymap with 10–15 BLV participants on their own AT (A11Y-34). Measures: task completion, errors, keys pressed that did nothing, requests for remapping, conflicts reported per AT. Each accepted change is a finding (`F-###`) and a change-log row here.
- **Open question for users (B07, with HP-11):** whether an alarm condition that stays on for minutes needs a spoken reminder. Today it is spoken once, and only `E-ALARM` and the log say that it is still on (§9.1).
- **B07 [CHECK] items for the explorer:** whether Escape in the explorer makes NVDA leave focus mode (§12); and that Option+arrows (Jump on macOS, KB-07) reach the explorer with VoiceOver on. VoiceOver's own keys are Ctrl+Option combinations (§12), so no collision is expected, but it has not been tried.

## Change log

| Date | Change | By |
|---|---|---|
| 2026-10-18 | v0 keymap, NavTree verb mapping, announcement templates, queue policy and earcon catalogue created. Not yet validated. | Kickoff |
| 2026-11-26 | §5.9 as built (B05-T03): completion is Primary+I (Ctrl+Space breaks KB-04), opening only on request (INFER, OD-30); F8, Shift+F8, Primary+F and Shift+Alt+F are app commands in the `editor` scope; Tab leaves the editor (no Tab-indentation preference yet). An Alt chord on macOS keeps the letter key it was pressed on (Option+Shift+F types "Ï"). Approved by the coordinator. | B05 UI session |
| 2026-11-01 | §5.5: the toggles' choices are saved over the profile, `mod.reset` added (palette only), the order of "Speech off" and "Speech on" fixed, the no-lockout rule added, and errors and alarms kept audible with speech off (both INFER, OD-30). Approved by the coordinator (B03-T09). | Lane U |
| 2026-11-01 | KB-04's "no Alt+arrows" scoped to Windows and Linux: Alt+arrows are webview history in WebView2 and WebKitGTK only (WKWebView uses Cmd), and on macOS Option+arrows are Jump (KB-07). The keymap lint follows. Option+arrows with VoiceOver added to the B07 [CHECK] items. No default binding changed. Approved by the coordinator (B03-T09). | Lane U |
| 2026-12-26 | §5.5: speech off also covers the announcements the UI makes itself, as the text already said; which of them count as errors is stated (INFER, OD-30). B05-T09, asked for by the coordinator. | B05 UI session |
| 2026-12-26 | §9.1: when a live stream's alarms are spoken, and what happens while a condition stays on (INFER). §15: the open question about a spoken reminder. Approved by the coordinator. | ECHOMETRIC lane |
| 2026-12-27 | §9.1: an outlier is an alarm from a robust z-score of 5 (INFER, F-320). Approved by the coordinator. | ECHOMETRIC lane |
| 2026-12-26 | §5.15 added: choosing what to hear, and what Play and the explorer say before there is a sound; §3 and §5.13 follow. Asked for by the coordinator (F-291). | Lane U session |
| 2026-12-26 | §5.7 as built: the list of open data with Show and Close. §5.14: saves name the files they include or link to, and a plain Save asks before it copies a new one (F-300, F-301). Asked for by the coordinator. | B05 UI session |
| 2026-12-26 | §6: dates are shown and typed as dates everywhere. §7: every question is answered at every level, and a refusal is spoken in terse mode (F-293). Asked for by the coordinator. | Lane U session |
| 2026-12-26 | §5.16 added: listening to a live stream; §5.3 and §5.10 follow. Designed by the Lane U session, approved by the coordinator. | B05 UI session |
| 2026-12-26 | §9.2 item 3: two messages about the live sound itself do not wait for a pause (F-311, F-313; INFER). Approved by the coordinator. | ECHOMETRIC lane |
| 2026-12-26 | §9.2 item 3: status and stream messages may be spoken whenever nothing sounds, also while a live stream waits or has run dry (INFER). Approved by the coordinator. | ECHOMETRIC lane |
| 2026-12-27 | §5.17 added: help for the focused element. §2: F1 also works in a dialog. The explorer's hint names F1. Approved by the coordinator. | Lane U session |
| 2026-12-27 | §5.18 added: what Primary+F does in each region; §4.2's "Find a value" is refused before it asks when there is nothing to find. Approved by the coordinator. | Lane U session |
| 2026-12-27 | §5.3: `transport.level`, without a default key. §9.2 item 4: its answer is said over the sound (INFER). Approved by the coordinator. | PLOTSONA lane |
| 2026-12-27 | §5.18 and §5.6: "Find in the table", with F3 and Shift+F3 (macOS also Cmd+G and Shift+Cmd+G) as new default keys, [CHECK] with every screen reader. Approved by the coordinator. | Lane U session |
| 2026-12-27 | §5.8: "Make an audification", Apply is heard, and the mark "Audification" removes what it cannot take; §5.15: what is said of a sound that is too long (F-324). Approved by the coordinator. | CURVASONA session |
| 2026-12-27 | §5.19 added: the profiles, and the polarity flip that a profile keeps. §5.4: P flips back too and is not undoable, since a profile is not part of the project's history. Approved by the coordinator. | Lane U session |
| 2026-12-28 | §5.8: leaving Presentation mode removes the musical settings, and says so (F-341). Approved by the coordinator. | Lane U session |
| 2026-12-28 | §2: a dialog's field has the focus as the dialog opens (F-342). Asked for by the coordinator. | Lane U session |
| 2026-12-28 | §5.10: the Checks tab, and `view.checks` in §5.1 (C05-T11, part 2). Approved by the coordinator. | ECHOMETRIC session |
| 2026-12-28 | §6: dates of any year have a text, and a place without one is never met with silence (B04-T09, F-330). Approved by the coordinator under the owner's delegation. | C05-T05 session |
| 2026-12-28 | §5.8: the section "Music, AXONOTE" (C04-T09): instrument, hearing it, and the scale with its cost. Design approved by the coordinator. | Lane U session |
| 2026-12-28 | §5.20 added: sending the notes to other programs (C04-T09b). Wording and design approved by the coordinator. | Lane U session |
