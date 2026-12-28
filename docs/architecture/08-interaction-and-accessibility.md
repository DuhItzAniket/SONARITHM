# 08 · Interaction and Accessibility Architecture

> **Status:** Baseline v1 (2026-10-18). Implemented in B03 (AUDAXIS v1), B02 (UI kit) and B07 (conformance).
> **Bindings and wording:** [design/keyboard-and-navigation.md](../design/keyboard-and-navigation.md). **Conformance:** [design/accessibility-conformance-plan.md](../design/accessibility-conformance-plan.md).
> **Requirements:** [A11Y-01..34](../research/design-rules.md#a11y-accessibility-requirements).

## 1. Principles

1. **One cursor, many modalities.** Sound, speech, braille, visual highlight and (later) haptics all render the *same* cursor (A11Y-10). No modality has private state.
2. **Overview first, then control, then the data** (Sharif et al. 2021; MAIDR). The default flow is: summary → play overview → explore → table.
3. **Structure is announced, not inferred.** Users always know where they are, what level they are on and where the boundaries are (Zong et al. 2022; A11Y-04, A11Y-07).
4. **The user's screen reader is the voice.** Speech goes through the user's assistive technology by default, preserving their voice, rate and braille routing (A11Y-19). Self-voicing is optional.
5. **Discrete steps underneath.** Every interaction resolves to a discrete navigation step, so keyboards, switches, gamepads and braille routing keys can all drive it (A11Y-27).
6. **The authoring UI is held to the same bar** as the exploration UI (A11Y-29).

## 2. The navigation model

AUDAXIS builds a **NavTree** for every compiled Score ([05 §8](05-compiler-and-score-ir.md#8-navtree-summary)).

```mermaid
flowchart TB
  D[Dataset<br/>title, summary L1/L2] --> S1[Series: temperature]
  D --> S2[Series: CO₂]
  D --> AX[Axes<br/>x: 1880–2025 year<br/>y: −0.5–1.3 °C]
  D --> IN[Insights<br/>max, min, outliers,<br/>change points]
  D --> F[Filters / facets]
  S1 --> G1[Segment 1880–1929]
  S1 --> G2[Segment 1930–1979]
  S1 --> G3[Segment 1980–2025]
  G3 --> P1[Point 1980]
  G3 --> P2[Point …]
  G3 --> P3[Point 2025]
  IN --> I1[Max 2024: 1.29 °C]
```

| Node kind | Children | Generated from |
|---|---|---|
| `Dataset` | Series, Axes, Insights, Filters | Score header, data, spec |
| `Series` | Segments (bins) | Data tracks (`TrackRole::Data`) |
| `Axes` | One node per axis, with range, unit and polarity | Channel ranges and legends |
| `Insights` | One node per annotation | ECHOMETRIC and CURVASONA annotations |
| `Segment` | Points | Semantic segments (trend-segment annotations that partition the series), else even bins of at least 8 points and at most 12 per series. The bin sizes are provisional (OD-18) |
| `Point` | — | A data row (`RowRef`) the track reads, in the encoder's time order, with its value (or none, for a missing value), provenance and onset. Without a time field, a field with role `category` or `label` names the points (bars) |
| `Node`, `Edge` (networks, Stage D) | Neighbours, incident edges | Graph data (Data Navigator model; requires H-05 before defaults ship) |

**Movement verbs** (keys in [keyboard-and-navigation](../design/keyboard-and-navigation.md)):

| Verb | Meaning | Example |
|---|---|---|
| Local | Parent / first child | Point → its segment; Series → first segment |
| Lateral | Same position in a sibling structure | Temperature @1980 → CO₂ @1980 |
| Spatial | Step along the ordering axis; jump by 10%; first/last | Next point; jump forward a tenth |
| Targeted | Jump to a landmark or a search result | Next insight; maximum; value nearest 1.0 °C |
| Where am I | Report position, level and neighbours | "Point 47 of 146, segment 1980–2025, series temperature" |

**Invariants** (property-tested): every node is reachable; no verb leaves the cursor undefined; boundary moves produce the boundary earcon and leave the cursor in place (Chart Reader "bonk", A11Y-08).

## 3. What a cursor move produces

```mermaid
sequenceDiagram
  participant K as Input (key/switch/gamepad)
  participant UI as UI (focus owner)
  participant H as Host / AUDAXIS
  participant RT as Audio thread
  participant AN as Announcer
  K->>UI: Next point
  UI->>H: nav.move(Spatial::Next)
  H->>H: resolve node, compose announcement
  H-->>UI: {node, highlight, announcement, cue}
  H->>RT: TriggerCue(point tone, value)   %% ≤ 150 ms
  UI->>UI: move visual highlight, update review line
  H->>AN: announce(text, priority, after = cue end)
```

| Output | Content | Controlled by |
|---|---|---|
| **Cue** | A short tone (≤ 150 ms) for the point's value, using the track's instrument and mapping. Boundary and invalid moves play earcons instead | Modality toggle "sonification" |
| **Announcement** | Composed text: value + unit, x position, optional series name, provenance qualifier for estimates, rank or insight tags | Verbosity (terse/verbose), part order (A11Y-12), modality "speech" |
| **Visual highlight** | Crosshair and marker on the plot; row selection in the table | Modality "visual" |
| **Braille review line** | A persistent focused text element with the current value. Braille "sparkline" for series overviews (A11Y-21) | Modality "braille" |

## 4. Announcement pipeline

```mermaid
flowchart LR
  C[Composer<br/>templates, locale,<br/>units, verbosity] --> Q[Announcement queue<br/>priority + supersede]
  Q --> SEQ[Sequencer<br/>after cue, on pause,<br/>rate limits]
  SEQ --> R{Route}
  R -->|default| SR[Screen-reader route]
  R -->|optional| SV[Self-voicing route<br/>tts crate]
  SR --> LR[ARIA live region<br/>managed announcer]
  SR -.evaluate A02/B03.-> NAT[Native notification<br/>UIA / NSAccessibility]
  SV --> DUCK[Duck sonification −20 dB<br/>while speaking]
```

| Concern | Policy |
|---|---|
| **Composition** | AUDAXIS composes each announcement from parts, each a message of the shared catalogue, joined by the localized `announce-join` message in the listener's order. Every announcement has a spoken form (unit names) and a display form (unit symbols) from the same value and precision (DL-P12). The provenance part of a value that is not stated plainly is added even if the listener's order leaves it out (B03-T03) |
| **Supersede** | Rapid navigation replaces queued, stale announcements. Only the latest cursor announcement survives (A11Y-17). Results, warnings, failures and status are never replaced: what waits together is spoken together |
| **Priority** | `polite` for navigation and status; `assertive` only for errors, device loss and true alarms |
| **Sequencing** | During playback, speech is suppressed except for alarms. On pause, the current value is announced (A11Y-09). During exploration, the announcement follows the cue (A11Y-20) |
| **Rate limits** | Streams: at most one announcement per N seconds per stream (configurable), with coalescing (A11Y-16) |
| **Routing (default)** | A single managed ARIA live region pair (polite and assertive) inside the webview. It uses the clear-then-set technique for reliable re-announcement. WebView2, WKWebView and WebKitGTK expose live regions to UIA, NSAccessibility and AT-SPI respectively |
| **Routing (native, to evaluate)** | Where live regions prove unreliable (queueing, double speech), a small Tauri plugin raises native notifications: `UiaRaiseNotificationEvent` on Windows, `announcementRequested` with priority on macOS. Linux stays on live regions/AT-SPI. Decided in the A02 spike and B03 |
| **Self-voicing (planned, B07-T11)** | `sonarithm-speech` (tts crate: SAPI/WinRT, AVSpeechSynthesizer, speech-dispatcher). For users without a screen reader or who prefer it. Because SONARITHM controls the timing here, it ducks the sonification bus while speaking |
| **Exports** | Speech never goes into the audio file. A WebVTT cue sidecar is produced instead ([06 §7](06-audio-engine.md#7-export)) |

**As built (B03-T07).** `sonarithm_app::speech::Sequencer` runs on the transport's control thread, which owns the player, so it can pause or duck playback itself. It takes AUDAXIS's queue as is and adds the timing: nothing but errors and alarms is spoken before the current cue ends or while an arrow key repeats (the queue keeps only the latest navigation meanwhile); during playback, navigation and earcon texts are logged and not spoken, status and stream notices wait for the pause (stream notices still expire after 10 s), and a response pauses playback first, or ducks it with the `duckInsteadOfPause` setting. Anything spoken while sonification plays is ducked by the render graph's ducker (`GainTarget::Duck`, `DUCK_LEVEL` = −20 dB) until the speech is estimated to end: words at the listener's rate (`speech.rateWpm`, 180 words per minute by default, TODO(verify) in B07), extended while a self-voicing engine reports it still speaks. On `transport_pause` the app core composes "Paused. <value>" for the point of the first series at the playhead (A11Y-09); `announce_repeat` (`nav.repeat`, R) speaks the last announcement again. Each delivery reaches the host as an `announcement` event; with `speech.route` set to `selfVoicing` and a speaker offered by the host, SONARITHM speaks it itself and marks it `selfVoiced`, so the host shows it without passing it to the screen reader. The app compiles with AUDAXIS registered (`Builder::with_navigation`), which builds the navigation tree and applies AUDAXIS's shaping (F-142).

**As built (B03-T04).** The UI has one announcer interface (`apps/desktop/src/announcer`) with both OD-05 routes behind it, chosen by the setting `speech.announcer` (OD-05, provisional):
- `liveRegion`, the default: a polite and an assertive `aria-live` region, present and empty from start-up. Each announcement clears its region, then sets the text 50 ms later, so a repeat is spoken again. What happens to a text still waiting is below.
- `native`: the host's `announce_native` raises a UI Automation notification on Windows (ADR-0025; how each kind is delivered is under "What waits"). Where the host has none, or the call fails, the announcement goes to the live regions, so nothing is lost.

**While a dialog, a menu or a list is open (F-294, 2026-12-27).** React Aria makes the rest of the page `inert`, which takes it out of the accessibility tree. The live regions carry `data-live-announcer`, so they stay in it. A test of an announcement made while something is open must check that its region is not inert: the region's text alone proves nothing. A dialog says each thing by one route: an alert inside it, or the announcer, never both.

**What waits (B05-T09, 2026-12-26).** Before, any newer announcement of the same politeness replaced one not yet set, so a result could wipe a warning the app core had just said. The announcer now follows the queue's policy ([keyboard §9.1](../design/keyboard-and-navigation.md)), for both routes and with no new protocol field:
- **Passing** texts are those the next command makes stale: the app core's with `interrupt` (navigation, responses, earcon texts), the UI's with a live kind, and what a held undo, redo or next-diagnostic key says. A newer one replaces the one that waits, so a held key builds no backlog.
- **Messages** are all the rest, and everything assertive. None is dropped. Texts that wait together become one, joined by the catalogue as separate sentences: the latest passing text first, then the messages in their order. A message that the next one repeats, alone or as its beginning, is said once.
- While texts keep arriving less than 50 ms apart, everything waits for the first pause. A message then follows the last of them.
- A message stays in its region for at least 50 ms before the region is cleared for the next text, as long as a clear needs to arrive (F-046). INFER: that this is enough for each screen reader is to be checked with NVDA and Narrator (HP-07).
- **The native route** tells the host which kind a text is (`passing`), and the host asks the screen reader to deliver every message and alert, and only the latest passing text (ADR-0025, amendment 2026-12-26). Texts joined with a message count as a message. TODO(verify) with Narrator: Microsoft does not say whether a later passing notification can still drop a waiting message.

**Self-voicing (decided by the coordinator under the owner's delegation, 2026-12-26).** A key press that moves the cursor cuts off whatever SONARITHM is speaking, a warning included. Screen readers do the same, and their users expect it. Nothing is lost for good: the app core sends every status and error to the UI whether or not it spoke it, and it stays in the announcement history (tests `a11y_24_a_warning_cut_off_by_a_move_stays_in_the_history` and `a11y_24_a_warning_that_self_voicing_cuts_off_stays_in_the_history`).

**Self-voicing is not in the desktop app yet.** The app core can speak through a voice the host gives it, but the desktop host gives none, no build enables `sonarithm-speech`'s `system` feature, and Preferences has no setting for it. `speech.route: selfVoicing` in the settings file therefore still goes to the screen reader. A voice alone would not be enough: the texts the UI makes itself, such as "Spec applied", never reach the app core's speech queue. B07-T11 builds both together, and v0.4.0 ships without self-voicing (decided by the coordinator under the owner's delegation, 2026-12-26). Self-voicing speaks announcements, not the focused control, so it does not replace a screen reader for someone who cannot see the screen.

**Alarms (2026-12-26).** A live stream's configured alarms come from its Score only, and go through the stream rate limiter (`RateLimiter::alarm`), so one event is never announced by two paths. The rule for repeats is keyboard §9.1's (INFER).

**Speech off (T, keyboard §5.5).** The app core marks what it queues while speech is off as `muted`. The UI's announcer does the same for the UI's own texts, above the route, so both routes follow: every text is written to the history, and only errors and alarms are spoken (INFER, OD-30). For the UI, these are assertive texts and polite ones marked `error`, which say that something was refused, failed or is missing. The UI takes the state from the app core's effective settings, at the start, after each toggle and when a project opens. Until the first answer other texts wait, and a host that cannot answer leaves speech on. "Speech off" and "Speech on" are the app core's own texts and are always spoken. The spec editor's status line, which NVDA reads at each change because it is the editor's description, is the description only while speech is on (F-238). The check of the expression in New function works the same way: with speech off it is text beside the field, and the field is marked and described by the reason only once Open has refused it. While the refused field has the focus, the announcer says the reason and the field stays as it is; it is marked and described when the focus leaves it, so that the reason does not come twice (F-294). Alerts and the key recorder's verdict are part of the page, which the screen reader reads itself, so speech off does not change them.

**Texts that change on the focused control.** NVDA reads the focused control's name, description, value and state again when they change (NVDA 2026.3.3's `event_nameChange`, `event_descriptionChange`, `event_valueChange` and `event_stateChange`). A control must therefore not be described by a text that changes while the user types, unless that text follows speech off. The controls were read through for this on 2026-12-26. These stay as they are:

| Control | What changes | Why it stays |
|---|---|---|
| Calibration sliders | The pixel and, once calibrated, its value | The value of the slider the user moves, set in the same step; the hints and the checks are not tied to the focus |
| Value dialogs of the explorer, Go to row, Go to a time | An error | Only when a value is committed or refused, not while typing |
| Connect to a live stream | An error | Only when Continue is refused; the hint changes with the source, while the focus is on the source |
| Choose file… in the export | The file's name, once it is chosen | The answer to the button; nothing else says it (F-309) |
| Export progress | The percentage, on the bar that has the focus | A value, not a description. NVDA beeps or speaks progress by the user's own NVDA setting |
| Inspector fields | An error, or the note that the value is the default | Once, in answer to a committed value |
| Play and Pause | The button's name, also when playback ends by itself | It is what the button does now. Chromium reports no changed name for a button's text, so NVDA does not read it (F-309) |
| Key recorder | The verdict | The answer to the keys just pressed |

The route is chosen in the shared UI code; the host only makes the platform call. The announcer speaks the `speech` text of every `announcement` event that is not `selfVoiced`, and never moves focus (test). The Status region's announcement log shows the `display` text. It is a `log` with `aria-live="off"`, because the announcer has already spoken each entry.

**React Aria's own announcements (#388, decided 2026-10-30).** React Aria Components announces some widget feedback through its own live region: selection changes in tables and lists, drag-and-drop instructions and results, and the combo box's option count. These stay. They answer the user's own action on the focused widget, are short, and are not timed against sonification. Everything from the app core goes through the announcer above. The Narrator walkthrough checks that the two never speak on top of each other (WALKTHROUGH.md §2).

## 5. Webview accessibility realities

The desktop UI runs in a system webview, so assistive technology treats it as **web content**. That brings the mature ARIA ecosystem, and also browse-mode behaviour that must be designed for:

| Issue | Design response | Verify in |
|---|---|---|
| NVDA and JAWS default to **browse mode** for web content, and capture arrow keys | Every region is a proper composite widget (`tree`, `grid`, `toolbar`, `tablist`), so screen readers switch to focus mode automatically. The chart exploration surface uses `role="application"` **only** inside the chart, with an accessible name, a description and an always-available help command | A02 (5), B03 |
| VoiceOver interaction model (VO keys, rotor) | Landmarks and headings for regions, rotor-friendly labelling, no reliance on VO-key combinations | B03 |
| Orca on WebKitGTK and Wayland is the least mature | It is part of the release matrix (A11Y-32). Known issues are tracked in the ACR. Electron is the fallback if it blocks (ADR-0002) | A02, B07 |
| Canvas and WebGL plots are invisible to assistive technology | The chart's accessible tree comes from the NavTree (DOM nodes generated on demand for the current neighbourhood), never from canvas pixels | B03, B04 |
| Focus visibility | Focus rings of 2 px or more with ≥ 3:1 contrast; nothing ever obscures focus (WCAG 2.4.11) | B02 |
| Focus in view after a change of size | When the text or the window changes size, the control with the focus is back in view as soon as the browser draws again: no frame is drawn without it. How soon that is depends on the browser; in a long dialog on a slow machine WebKit took more than half a second. A control that the person has scrolled away from stays where it is (F-248, F-249, F-353) | B02 |
| Shortcut conflicts | Single-key shortcuts are only active while the chart has focus, and can be remapped or disabled (A11Y-06). Default bindings avoid Insert, CapsLock and Ctrl+Option combinations | B03 |

## 6. Modalities, profiles and settings

- **Modalities** (A11Y-10): `sonification`, `speech`, `braille`, `visual`, `haptics` (future). Each toggles independently and persists in the user profile.
- **Profiles** (SDR-38) bundle pitch range, polarity flips per concept, timbre preset, discrete vs continuous mark preference, pace, verbosity, announcement order, modalities and keymap overrides. Presets ship for "BLV chart reading", "Analyst", "Classroom" and "Presentation" ([sound-design](../design/sound-design.md)). Profiles are portable JSON, schema-validated and importable.
- **Precedence** ([12 §3](12-cross-cutting-concerns.md#3-configuration-and-settings), [ADR-0020](../decisions/0020-profile-format-v1.md)): built-in defaults < user settings < active profile < project profile < spec < explicit UI action. The effective value of any setting is inspectable, and announced on request.

**As built (B03-T08).** `sonarithm-app::profile` holds the profile document (format 1.0; schema `schemas/sonarithm-profile-1.schema.json`), the five presets of sound-design §13 as read-only proposals, and the layer merge. Interaction settings (verbosity, part order, modalities, speech, keymap) are resolved field by field in the app core and drive the announcer and the sequencer. Sound preferences become the effective spec: the app core fills pitch range, instrument, pace and context cues where the spec is silent, and writes every polarity a profile decides (by concept or by the one-key flip) as an explicit value resolved with NUMISONA, so the compile never sees a profile and the render manifest's spec alone reproduces the Score. `settings_effective` lists each value with its layer (`default`, `settings`, `profile`, `project`, `spec`, `session`). Keys never come from a project's profile: a shared file must not rebind someone's keyboard, so opening such a project sends `SNR-APP-092` as a settings notice (B03-T09, approved 2026-11-01). `settings.keyboard.singleKeyCommands` is the explorer's group switch (KB-02), and `settings_set` refuses reserved chords (§13 rule 6) with `SNR-APP-091`; `profile_flip_polarity` is the one-key flip (FR-032), saved in the active profile (a copy when a preset or nothing is active) and followed by a recompile; the project profile is `profiles/project-profile.json` in the bundle, saved with `profile_save` and the ID `project`.

**As built (B05-T10), in the desktop app.** The Profiles dialog and the flip beside the Inspector's choice ([keyboard §5.19](../design/keyboard-and-navigation.md#519-profiles-b05-t10)) send the profile commands. The UI compiles after a change of the profile's sound, because `profile_activate` and `profile_save` do not. No profile, reset, setting or project leaves speech, sonification and braille all off (`SNR-APP-094`, [ADR-0017 "Modality toggles"](../decisions/0017-ipc-protocol-v1.md#modality-toggles)): what can be refused is refused, and otherwise speech stays on and the notice `speech_kept` says so. A project's own profile cannot be edited in the app yet.

## 7. Non-audio equivalents (Deaf, hard-of-hearing and DeafBlind users)

Every sonified insight has a text, visual or braille equivalent (A11Y-24):
- an insights list and data table (always available);
- a visual highlight of the cursor and insights;
- WebVTT cue sidecars on export;
- earcons with text equivalents in the announcement history panel;
- a braille review line.

## 8. Input methods

| Input | Support |
|---|---|
| Keyboard | Full (A11Y-05); F6 region cycling; command palette for every action |
| Pointer | Hover and scrub on plots, with single-pointer alternatives to dragging (A11Y-26); the minimum target size is met |
| Switch access / scanning | The discrete-step model plus the command palette. A "next action" scanning order is defined for the transport and the cursor |
| Gamepad | D02 maps it for RESONUM excitation; navigation mapping is optional from B03 (DIXTRAL precedent) |
| Braille routing keys | Routing on the review line moves the cursor to the corresponding point (where the screen reader supports it) |
| Voice commands | Out of scope until Stage D; OS-level voice control works through standard accessibility |

## 9. Localization of announcements

Templates are localized with **Fluent** (`fluent-rs` in `sonarithm-i18n` on the Rust side; the same catalogue files and message IDs in the frontend, [12 §5](12-cross-cutting-concerns.md#5-internationalization-and-localization)). Numbers, dates and units are formatted with ICU4X per locale. Unit names are spoken in full at verbose and abbreviated at terse ("°C" → "degrees Celsius"). English ships in B03 and a second locale in B07 to prove the pipeline.

## 10. Open questions (tracked in [open-decisions](../planning/open-decisions.md))

| ID | Question | Settled by |
|---|---|---|
| OD-05 | ARIA live regions only, or a native notification plugin, per OS? | A02 spike (5), B03 |
| OD-06 | Default keymap for lateral and local moves | B07 co-design round 1 |
| OD-07 | Is the timbre treatment for low-confidence data helpful or confusing for BLV users? | H-06 / P08 study (D06) |
