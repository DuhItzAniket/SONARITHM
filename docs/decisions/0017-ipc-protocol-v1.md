---
status: accepted
date: 2026-10-21
decision-makers: ["@DuhItzAniket"]
consulted: ["coordinator agent (Claude Code), under the owner's delegation of ADR approvals"]
---

# 0017 · IPC protocol v1: one request type in the headless app core

## Context and problem statement

Stage B builds the desktop app as a thin Tauri host over the headless app core `sonarithm-app` ([09 §1–§2](../architecture/09-desktop-app.md), [01 §4](../architecture/01-overview.md#4-containers-c4-level-2)). [ADR-0011](0011-typed-ipc-ts-rs.md) chose ts-rs for the payload types but left the protocol itself open: where it lives, how requests, replies, events and errors are shaped, how it is versioned, and how binary views are laid out.

OD-15 was closed on 2026-10-21 on condition that the Tauri host stays a thin adapter: all app logic, session state, transport and the IPC protocol live in `sonarithm-app` and are testable without Tauri, so a later fallback to Electron changes only the host ([implementation plan §3.1](../planning/implementation-plan.md#31-how-stage-b-runs)). The IPC protocol is a contract (AGENTS.md rule 11; [rfcs/README §1](../rfcs/README.md#1-when-an-rfc-is-required)), so its first version is recorded here before B01-T01 implements it.

## Decision drivers

* OD-15: the host only translates; Electron (napi-rs) or a test harness must be able to drive the same protocol.
* Rust is authoritative for session, spec, transport and cursor state (09 §3).
* No JSON on hot paths; bulk data is binary (F-040, F-041, PB-09).
* Generated types only (AGENTS.md rule 10, ADR-0011); typed errors with `code`, `message`, `hint` and `pointer` (12 §1).
* Mismatched host and UI builds fail fast with a clear error (09 §2.2).
* Accessibility: playback starts only on a user command (A11Y-15), and every change a listener must know about reaches the UI as an event it can announce.

## Considered options

* **A. One `Request` enum and one `Reply` enum in `sonarithm-app::ipc`, an `Event` enum for channels, a dispatch function the host calls.**
* B. One `#[tauri::command]` function per command, with argument structs in `sonarithm-app`.
* C. tauri-specta for typed commands.

## Decision outcome

Chosen option: **A**, because the whole protocol, including command names, then lives in one framework-agnostic crate that tests drive directly, and a host is a few lines of translation.

### 1. Where it lives

`sonarithm-app` has a module `ipc` with `Request`, `Reply`, `Event`, `IpcError`, `PROTOCOL_VERSION` and the binary view header. `App::dispatch(Request) -> Result<Reply, IpcError>` is the only entry point for commands (with three exceptions: `table_find` in "Finding a cell", `announce` in "Announcements from the UI" and `lint_fixes` in "Checks"); `App` is `Send`, and a host keeps it behind one lock. The app core drives itself: its own control thread owns the audio player (whose device stream is not `Send` on every OS) and ticks it every 10 ms, and long work runs in the job queue on worker threads. Those threads hand events to the host's `EventSink` directly, so the host never polls. `sonarithm-app` has no Tauri, Electron or webview types.

### 2. Commands and replies (JSON)

A request is an adjacently tagged object; the command names are those of [09 §2.1](../architecture/09-desktop-app.md#21-command-surface-initial):

```json
{ "command": "transport_seek", "args": { "seconds": 12.5 } }
{ "command": "transport_play" }
```

A reply is tagged by `reply`, for example `{ "reply": "transport", "status": "paused", "positionS": 12.5, … }`. Field names are camelCase in JSON, as in the spec. The host returns the reply as the command's result and the `IpcError` as its rejection. A host may expose one handler per command or one generic handler; the JSON is the same either way.

Every transport command replies with the authoritative `TransportState`. The UI renders it and never assumes an intent succeeded.

> Amended 2026-12-28, F-327 and F-328: where a new Score starts, and with which series. Decided by the coordinator under the owner's delegation. No protocol change.

A `compile` that makes a Score of other data than the one before leaves the transport `stopped` at 0, without a loop; the speed stays. Other data means another source in the spec: another dataset, file or sheet, chart, or function or range of x; records written in the spec are other data as soon as one changes. The series that filters took out of the old Score are all in the new one, also when a track has the same name. A compile on the same data keeps the filters and the position, as far as the new Score goes. A loop over the whole Score then covers the whole new one; any other keeps its seconds, and ends if it no longer fits. Live listening has its own rules (above and "Listen live").

> Amended 2026-11-28, B06-T06: `TransportState.liveBand` added, approved by the coordinator under the owner's delegation, additive.

While playback is live, `liveBand` (a `LiveBand`, `{ startS, endS }` in Score seconds) is the band behind the newest data that the app core keeps the playhead in; it is `null` otherwise. While the playhead catches up from further behind, the band starts at the playhead (2026-12-26, F-313). The UI limits its seeks to it and never repeats the app core's lag constants. `PROTOCOL_VERSION` stays 1 (§5).

> Amended 2026-12-06, B06-T06 review: `transport_seek_by` added, approved by the coordinator under the owner's delegation, additive.

`transport_seek_by { deltaS }` moves the playhead by `deltaS` seconds from where the app core's playhead is now, not from the last state the UI saw, which can be one anchor period (2 s) old. Back and Forward send it. The app core clamps every seek, absolute or relative, to the Score and, while live, to `liveBand`; the UI says the position of the reply, never one it computed.

> Amended 2026-12-27, A05-T13: `TransportState.output` added. Approved by the coordinator under the owner's delegation, 2026-12-27; additive, so `PROTOCOL_VERSION` stays 1.

`output` says which output the open device plays through ([ADR-0016](0016-windows-low-latency-backend.md)), and is `null` while no device is open: `raw` (Windows, the device gets the sound as it was sent), `normal` (Windows, because RAW failed: the computer's sound enhancements can make it louder), `cpal` (the usual output on macOS and Linux, the last resort on Windows, there with the same enhancements) or `silent` (a device for tests). It is for a diagnosis: the app core does not announce it, and a step from `raw` to another output is not announced beyond "Audio device changed to …".

Spec and data problems are results, not errors: `compile` replies with a `CompileReport` (diagnostics with codes, rules and JSON pointers, and whether a Score was produced). `IpcError` is for commands that could not run.

### 3. Errors

```json
{ "code": "SNR-APP-003", "message": "No dataset is open with the ID d7.", "hint": "dataset_open returns the IDs of open datasets.", "pointer": null }
```

`code` is a stable `SNR-<AREA>-<NNN>` code from the registry (12 §1); `sonarithm-app` adds the area `APP`. `message` and `hint` follow the 12 §1 message style; `pointer` is a JSON pointer into the spec when the error concerns one.

### 4. Events (channels)

`Event` is tagged by `event`. The app core hands events to an `EventSink` the host implements; each event names its channel:

| Channel | Events | Rate |
|---|---|---|
| `clock` | Clock anchors: transport status, position, speed, the host time of the block and the output latency (`outputLatencyS`, see Clock anchors below) | On change and every 2 s (06 §9) |
| `jobs` | Job progress, finished, failed, cancelled | On change, at most 10 per second per job |
| `diagnostics` | Diagnostics outside a reply (for example from a background compile) | On change |
| `announcements` | Text for the announcer (B03) | Rate-limited per 08 §4 |
| `app` | Rare app-wide notices: device changed or lost, settings recovered, the project changed, the window asked to close | Rare |
| `cursor` | The one cursor: every move and every change of the data under it (see Cursor below) | On change |
| `meters` | Binary meter frames, never JSON (see Meter frames below) | At most one every 1/30 s while playing, plus one last frame when playback stops |

#### Clock anchors

> Amended 2026-10-30, B04-T04: `outputLatencyS` added, approved by the coordinator, additive.

A `ClockAnchor` carries the transport, `hostTimeS` (the device's playback time of the anchor's block, when the backend reports one), `seq`, and `outputLatencyS: number | null`. That is how far the heard sound lags the engine's position, in seconds; the UI's playhead shows `positionS − outputLatencyS × speed` (06 §9).

The order of precedence is:

1. the device's calibrated latency where one is stored (ADR-0016, "Per-device latency calibration": "a loopback self-test where the platform offers one, otherwise a stored offset"; stored as `audio.calibratedLatencyS` in the settings, B04-T04);
2. then the backend's reported latency;
3. then `null`, which the UI takes as "no correction", never as a guessed value.

The app core computes it on the control thread when it builds the anchor, never in the audio callback. Adding the field did not change `PROTOCOL_VERSION` (§5).

| Date | Change |
|---|---|
| 2026-10-30 | `outputLatencyS` added (B04-T04), citing ADR-0016 §"Per-device latency calibration"; approved by the coordinator, additive |
| 2026-10-31 | `cursor_set`, `cursor_get` and the `cursor` event and channel added (B04-T06): Rust's one cursor, with an origin that decides what is spoken (INFER, OD-30); approved by the coordinator, additive |
| 2026-11-01 | `function_check`, `function_open` and `audify_calculate` added (C03-T08): a function opens as a dataset the cursor and the cues work on, and the SDR-31 calculator; approved by the coordinator, additive |
| 2026-11-01 | `nav_move`, `nav_where` and the `nav` reply added (B03-T09); `CursorState.node` may be any navigation node, `path` levels gain the axes, insights and filters levels, `CursorState.excluded` lists the filtered series and `TransportState.excludedTracks` the tracks playback leaves out; approved by the coordinator, additive |
| 2026-11-01 | `modality_toggle` and `choices_reset` added (B03-T09), with `Settings.choices`, `AnnouncementInfo.muted` and `TransportState.muted`; speech, sonification and braille are never all off (`SNR-APP-094`), and errors and alarms are never muted (both INFER, OD-30); approved by the coordinator, additive |
| 2026-11-01 | `braille_route`, `CursorOrigin::braille` and `CursorState.braille` (a `BrailleState`) added, and the settings gain `braille` (`mode`, `cells`) (B03-T10); approved by the coordinator, additive |
| 2026-11-26 | Functions, Projects: project format 1.1 stores a function dataset as its definition, so `SNR-APP-089` and the autosave notice are retired (C03-T08, RFC-0002 §12); no command or reply changes |
| 2026-11-28 | `nav_query` and `NavQuery` added (B03-T09): the query menu's summary, minimum, maximum, range and value at x, answered as a response announcement without moving the cursor; `NavQuery` is non-exhaustive for ECHOMETRIC's statistics (C05-T06). `NavResult.cue` added: whether the move played the point's cue. Designed 2026-11-01; approved by the coordinator under the owner's delegation, 2026-11-28; additive |
| 2026-11-28 | The settings gain `keyboard.singleKeyCommands` (KB-02's group switch) beside the existing `keymap` (B03-T09). `settings_set` refuses a reserved combination with `SNR-APP-091`; keys in a project's profile are ignored with the settings notice `SNR-APP-092` (ADR-0020, amended the same day). Designed 2026-11-01; approved by the coordinator under the owner's delegation, 2026-11-28; additive |
| 2026-11-28 | `function_info { dataset }` added (#498 review): the function behind any open dataset by its ID, replying `function_details { dataset, function? }`, so the Inspector shows a second function, or one reopened from a project, and not only the last `function_open`. Approved by the coordinator, additive |
| 2026-11-28 | `TransportState.liveBand` and `LiveBand` added (B06-T06): the live playhead's band, so the UI's seeks stay where the app core keeps the playhead; approved by the coordinator under the owner's delegation; additive. The injectable `StreamConnector` in `AppConfig` is an app-core API for tests, not part of the protocol |
| 2026-12-06 | B06-T06 review, three additions: `transport_seek_by { deltaS }`, a seek from the app core's true position, with every seek clamped to the Score and the live band; `stream_set { id, paused, hidden }`, both flags in one call, so resuming a hidden stream never shows its notices for a moment; `StreamOfferInfo.host`, the host of a network file path, read from its text, for the consent prompt. `stream_offer` no longer touches the filesystem; a file is resolved in `stream_connect` (§7). Approved by the coordinator under the owner's delegation; additive |
| 2026-12-06 | `NavQuery` gains `mean`, `median`, `mode`, `standardDeviation`, `sum` and `count` (C05-T06): ECHOMETRIC's statistics over the cursor's series, worded by AUDAXIS as a response announcement; the reply is unchanged. Approved by the coordinator under the owner's delegation, 2026-12-06; additive |
| 2026-12-10 | No protocol change (C04-T04 app transport): `compile` prepares the spec's instruments, and its report may carry `SNR-APP-099` (a SoundFont not read in an unsaved session, naming its tracks) or `SNR-APP-100` (one that could not be prepared). Where the files are read from is in §7. Approved by the coordinator under the owner's delegation |
| 2026-12-26 | No protocol change: an export from an unsaved session whose spec names a SoundFont by a relative path fails (`EXPORT_FAILED`, asking the user to save the project first) instead of writing a file played by the mallet (§7; ADR-0014 amendment 2026-12-26). Approved by the coordinator under the owner's delegation |
| 2026-12-26 | No protocol change: `compile`'s report may carry `SNR-RENDER-001` as a warning (a track names an instrument that does not exist, so live playback plays the mallet), said once; an export of that Score fails (`EXPORT_FAILED`) and writes nothing. Approved by the coordinator under the owner's delegation |
| 2026-12-26 | No protocol change: an export of a Score with glides on a SoundFont track fails (`EXPORT_FAILED`) and writes nothing. The `SNR-ENG-523` warning, already in `compile`'s report, is now also said once. Approved by the coordinator under the owner's delegation |
| 2026-12-26 | Project state, saving and closing (B05-T09): `project_get`, `project_data_choice` and the events `project_changed` and `close_requested` added; `ProjectSummary` gains `unsavedWork`, `embedsData` and `needsDataChoice`, `ProjectDatasetInfo` gains `canLink`, `project_save_as` gains `overwrite`; `SNR-APP-101`; the host command `close_window`; `project_save` keeps each dataset's storage. Approved by the coordinator under the owner's delegation, 2026-12-26; additive |
| 2026-12-26 | No protocol change: filters will also take out the excluded series' markers and insight cues ("Filters and playback"; [RFC-0009](../rfcs/0009-echometric-insights-in-the-score.md) §3, task C05-T14, implemented 2026-12-26). Approved by the coordinator under the owner's delegation |
| 2026-12-26 | No new field, command or event: an announcement is also `muted` when it repeats an alarm that is still on, or is a hidden stream's notice ("Modality toggles"; keyboard §9.1). Approved by the coordinator under the owner's delegation |
| 2026-12-26 | `RelinkReason` gains `readDifferently` ("Relinking linked data"; RFC-0008 §13, F-254): the linked file matches its recorded size and SHA-256, but this version reads another table from it. It also gains `unchanged` (RFC-0008 §14): the file matches and gives the same table, so it was only unavailable before. Approved by the coordinator under the owner's delegation; additive |
| 2026-12-26 | No protocol change: after `project_save_as`, `ProjectSummary.name` follows the new file when it was "Untitled" or the old file's name (RFC-0002 §15). Approved by the coordinator under the owner's delegation |
| 2026-12-26 | `settings_notices` added, with the `settings_notices` reply, and `notice` in the `settings_notice` event ("Settings notices"; F-239, F-286, task B01-T08). A settings file that cannot be used is kept before it is replaced, and changes that cannot be saved apply for the session instead of failing. Approved by the coordinator under the owner's delegation, 2026-12-26; additive |
| 2026-12-26 | "Listen live": `stream_fields` and `spec_live` added; `live_start` gains `play` (default `false`); `TransportState` gains `liveStream` and `liveWaiting`; `StreamInfo` gains `topic`, `playable`, `quiet` and `repaired`, and its `target` drops the URL's query. Changed behaviour, no new shape: `live_start` unloads the old Score, `live_stop` and `transport_stop` end listening and unload the last window, and `compile` checks a stream spec against the rows received, `ok` with no `score` before any come. Approved by the coordinator under the owner's delegation, 2026-12-26; additive |
| 2026-12-27 | "Finding a cell": `table_find` added, with the `table_match` reply, `TableQuery`, `TableCell`, `FoundCell`, `SNR-APP-105` and `SNR-APP-106`. A host runs it outside its lock on the app core (`App::table_search`), the one exception to §1's single entry point. Approved by the coordinator under the owner's delegation, 2026-12-27; additive |
| 2026-12-27 | `TransportState.output` and `OutputMode` added (A05-T13, ADR-0016): which output the open device plays through, for a diagnosis (F-032). Approved by the coordinator under the owner's delegation, 2026-12-27; additive |
| 2026-12-27 | `FunctionInfo` gains `spoken` ("Functions"): the summary as the UI announces it, what was found first and a long expression shortened; `summary` stays the sentence to read. Approved by the coordinator under the owner's delegation, 2026-12-27; additive |
| 2026-12-28 | No protocol change (C04-T11): an export of a Score with glides on a SoundFont track works, which ends the row of 2026-12-26 on it. `compile`'s report may carry `SNR-ENG-525`, a warning that such a glide can fall silent on a SoundFont that fades out by itself, once the file is read; it is said once. Part of the C04-T11 proposal, approved by the coordinator under the owner's delegation |
| 2026-12-28 | `ExportResult` gains `diagnostics: DiagnosticInfo[]` (C04-T11): what the render warned about, in the order reported, empty when nothing. Not what the compile's report says already. The export dialog shows each message and says the first after the result, with how many more there are. Additive: a build of the UI that does not know the field ignores it, and `PROTOCOL_VERSION` stays 1. Approved by the coordinator under the owner's delegation |
| 2026-12-27 | `SettingsNotice` gains `speech_kept` (B05-T10, "Modality toggles"): no profile, reset, setting or project leaves speech, sonification and braille all off (`SNR-APP-094`; INFER, OD-30). Approved by the coordinator under the owner's delegation; additive |
| 2026-12-28 | "Announcements from the UI": `announce` added, with `TextKind`, `AnnouncementInfo.ticket` and `SNR-APP-107` (B07-T01 part 1; it takes over part 2 of B07-T11). A host runs it without its lock on the app core (`App::ui_texts`), the second exception to §1's single entry point. Approved by the coordinator under the owner's delegation, 2026-12-28; additive |
| 2026-12-28 | "The tutorial": `tutorial_open`, with `TutorialData`, `ProjectSummary.tutorial`, `settings.tutorial` and `audio.firstLevel` added; the quiet first start (HS-03) is stored (B07-T01 part 2). Approved by the coordinator under the owner's delegation, 2026-12-28; additive |
| 2026-12-28 | "The tutorial": data for practice from a seed, `TutorialData::Practice` (B07-T01 part 4). Approved by the coordinator under the owner's delegation. Additive |
| 2026-12-28 | "Checks" (C05-T11): `lint_list`, `lint_fixes`, `suggest_mappings` and `insight_list` added, with the replies `lint`, `lint_fixes`, `suggestions` and `insights`; a host runs `lint_fixes` outside its lock on the app core (`App::lint_fixes`), and `SNR-APP-109` says that it ended early; `spec_apply` gains the optional `generation`; `nav_query` gains the optional `series`, with `SNR-APP-108`. The `test` operation of `spec_apply` compares numbers by value, as RFC 6902 §4.6 says. Approved by the coordinator under the owner's delegation, 2026-12-28; additive, so `PROTOCOL_VERSION` stays 1 |
| 2026-12-28 | "Musical settings" (C04-T09): `music_scales` and `instrument_preview` added, with their replies, `ScaleInfo` and `PreviewRefusal`; `SpecEffective` gains `instruments`. One call answers for all 14 scales, because every option in the list says how many pitches it leaves. The costs count the ends of the pitch range, where a pitch can move further than half a step, because it never leaves its range. Approved by the coordinator under the owner's delegation, 2026-12-28; additive |
| 2026-12-28 | "Live output" (C04-T09b): `live_outputs`, `live_output_offer`, `live_output_open` and `live_output_close` added, with the replies `live_outputs` and `live_output_offer`, `LiveOutputTarget`, `LiveOutputInfo`, the event `live_output_closed`, `SNR-APP-110` and `SNR-APP-111`. MIDI ports and OSC sockets open only with a token that a person's choice uses up (ADR-0012). Approved by the coordinator under the owner's delegation, 2026-12-28; additive |
| 2026-12-28 | §6: the column types `7` (numbers as text) and `8` (values that are not shown), header version 3; "Finding a cell": decimals and large integers match exactly, and `missing` never finds a value that is not shown (B04-T09, F-330). Approved by the coordinator under the owner's delegation; additive, so `PROTOCOL_VERSION` stays 1 |

#### Cursor

> Amended 2026-10-31, B04-T06: `cursor_set`, `cursor_get` and the `cursor` event added, approved by the coordinator, additive (as `outputLatencyS`).

**One owner (A11Y-10, 09 §3).** Rust's cursor is the only cursor. The table, the plot, the breadcrumb and the readout show it. B03-T09's `nav_move` and `nav_where` must read and update this same cursor; they do not add a second one.

* `cursor_set { dataset, row, origin }` moves it to a dataset row and replies `cursor`. `row` counts from 0 in the dataset's first table (a table page's `__snr_row`). A row outside the dataset fails with `SNR-APP-087`, an unknown dataset with `SNR-APP-002`.
* `cursor_get` replies `cursor`.
* A `cursor` event on the `cursor` channel follows every `cursor_set` and every change Rust makes, so every view shows the same cursor.
* `CursorState { seq, dataset, row, x, node, path, origin }`:
  * `seq` orders them.
  * `dataset` and `row` are `null` when there is no cursor.
  * `node` and `x` come from the compiled Score's navigation tree when the row is one of its points; a row read by several tracks takes the first series' point.
  * `path` lists `{ level, label }` from the dataset down. `level` is `dataset`, `series`, `segment` or `point`, which the UI names through its catalogue; `label` is a data name, shown as it is.
  * `origin` is `table`, `plot` or `nav` for a `cursor_set`, and `null` when Rust moved it.

**What is spoken (INFER, OD-30).** A move from the table is not announced: the screen reader already reads the focused row, and SONARITHM speaking it too would say it twice. Moves from the plot and the explorer are announced as arriving at the point, in the listener's verbosity. No design rule covers this yet, so the choice is marked INFER; the NVDA walkthrough confirms or changes it (OD-30). The point cue on a move is not built yet: the app core has no point-cue builder (B03-T09 and B03-T12).

**The data changes under it.** After every command, Rust checks the cursor against the open datasets:

* a closed dataset, or a project opened or started (which replaces every dataset, even one with the same ID), clears it;
* a chart's corrections (an edit, an undo or redo, an import) keep it on its point, by the point's stable ID, whatever row that is now. A point that is gone gives way to the next point in the table that is left, else to the previous one, else to no cursor;
* a compile that makes its row a point adds `node`, `x` and the path.

Each change sends a `cursor` event with `origin: null`; so does a move to a neighbour that now has the same row number. It is not announced: the view that made the correction says the result. A `cursor` event never moves the keyboard focus (B04-T06).

**Between a correction and the next compile (2026-12-26, F-246).** A correction does not compile, so the navigation tree still counts the rows of the Score before it. Rust matches the two by the point's ID: `node`, `x`, `path` and the cue are those of the point on `row`. A point added since the compile has no `node`. An explorer move onto a point deleted since gives a `row` of `null`, and a braille routing key onto one leaves the cursor where it is. Until the compile, playback and announcements give the values from before the correction. The UI compiles soon after every correction (Chart points and edits, below), so this lasts only until then, or for as long as that compile fails. This clarifies behaviour; no message changes.

#### Functions

> Amended 2026-11-01, C03-T08: `function_check`, `function_open` and `audify_calculate` added, approved by the coordinator, additive (as `cursor_set`). `PROTOCOL_VERSION` stays 1 (§5).

**Why a function opens as a dataset.** `spec_set` with a `function` source compiles headless (C03-T07), but the cursor, `table_page`, `view_get` and the readout are keyed on an open dataset. A function without one could not be shown in the table or the plot, and the one cursor (A11Y-10) would have nothing to point at. So `function_open` samples the function into a dataset, and specs read it as `{ "kind": "dataset", "id": "dN" }`. The `critical-points` analyzer and the function cues read the function from the table's own metadata (07 CURVASONA), so they work on a dataset source unchanged.

* `function_check { expr, variables? }` reads an expression without sampling it and replies `function_check { ok, canonical, diagnostics, span }`. A bad expression is a result, not an error: `ok` is `false`, `diagnostics` holds its one diagnostic (`SNR-ENG-400` to `403`), and `span` is `[at, len]` in characters as the message counts them, when the error has a place. It opens nothing, so an expression field can call it while the user types.
* `function_open { expr, domain, samples?, step?, variables?, name? }` samples the function (CURVASONA's limits) and opens it as the next dataset. It replies `function { dataset, function }`. `dataset` is the `DatasetSummary` `dataset_open` gives (fields `x`, `y`, `dy`, all `synthetic`; the name defaults to "f(x) =" followed by the canonical expression, such as `f(x) = x^3 - 3*x`). `function` is `FunctionInfo { canonical, summary, spoken, criticalPoints }`: `summary` is one sentence to read, with the whole expression, and `spoken` the same to announce (2026-12-27): what was found first, and an expression of more than 60 characters cut at an operator and called shortened (INFER). Each `CriticalPointInfo { kind, x, end?, y?, row?, text }` gives CURVASONA's stable label, its place, and `row`, the first dataset row its insight covers, where its cue sounds and where `cursor_set` goes to reach it. Sampling errors are `IpcError`s with CURVASONA's code (`SNR-ENG-400` to `404`). `dataset_close` closes it.
* `audify_calculate { dataset, time?, k?, topHz? }` replies `audify_readout { k, fsHz, samples, series, durationS, bandHz, audibleHz, codes }`: the SDR-31 calculator for the series an `audify` track would play, on the encoder's own grid and with its rule for k (`k`, else `topHz`, else SDR-44's 4 kHz top), so the calculator and a compile agree. `codes` lists `SNR-ENG-461` or `462` when they would apply (`462`, a band that is all inaudible, is an error a compile refuses on, so a host shows that readout as "will not compile"), and `SNR-ENG-467`, a note, when some of it can be heard and it is shorter than 0.2 s (RFC-0007 amendment 4); k out of bounds, too many samples or no series are `IpcError`s with `SNR-ENG-463`, `464` or `465`. When the request has no k and the one chosen from the rows is out of bounds, `463`'s message is in the listener's language and says that the rows are too far apart, or too close together, and how far; the shape is unchanged (F-258).
* **Limits.** Before anything is read, an expression over 4096 bytes or more than 64 variables is refused with `SNR-APP-088`; the expression language's own limits (1024 characters, 16 variables, ADR-0028) then apply.
* `function_info { dataset }` (2026-11-28, #498 review) replies `function_details { dataset, function }`. `function` is the dataset's `FunctionInfo`, sampled again from the definition the dataset keeps, so it is the same as `function_open` gave, also for a function reopened from a project. It is `null` for a dataset that is not a function. An unknown ID is an `IpcError` (`SNR-APP-` unknown dataset). The Inspector asks for it by the shown dataset's ID instead of keeping the last `function_open` reply, so a second function shows its own critical points. Additive; `PROTOCOL_VERSION` stays 1 (§5).
* **Projects.** A project, and every autosave, stores a function dataset as its definition and samples it again on open (project format 1.1, [RFC-0002 §12](../rfcs/0002-project-format-v1.md#12-amendment-1-2026-11-01-format-11-function-datasets-and-unknown-storages)). Before 1.1, saving one failed with `SNR-APP-089` and autosave left it out and said so once; 1.1 retired both (C03-T08). `function_open` holds a source to the same checks as a spec's function source (`SNR-SPEC-051`: the domain, at least 2 samples, a positive step, not both `samples` and `step`).

No event is added. A `cursor` event follows only under the rules above (Cursor).

#### Navigation

> Amended 2026-11-01, B03-T09: `nav_move`, `nav_where` and the `nav` reply added, and `CursorState` widened, approved by the coordinator, additive.

**The same cursor (A11Y-10).** The chart explorer's verbs move the cursor of `cursor_set`. Beside the row, the cursor keeps the explorer's node, its x position, its series and the series the filters took out (AUDAXIS's `Cursor`).

* A table or plot move puts the node on the row's point, keeping the excluded series. A row that is not a point leaves no node.
* A verb moves the node, and the row follows it: a point's own row; for a series or a segment, the series' point nearest the cursor's x. An axis, an insight group or a filter leaves the row where it was.
* A compile renumbers the nodes, so the node is found again from the row, and the excluded series and the explorer's series by their tracks (labels need not be unique: two tracks can read one field).
* A table or plot move keeps the explorer's series when the row is a point there; otherwise it takes the first series the filters keep.

**Commands.**

* `nav_move { verb }` applies a verb (keyboard-and-navigation §4.2) and replies `nav`. `verb` is tagged by `verb`: `next`, `previous`, `jumpForward`, `jumpBack`, `first`, `last`, `into`, `out`, `activate`, `nextSeries`, `previousSeries`, `maximum`, `minimum`, `nextInsight`, `previousInsight`, `{ verb: "landmark", landmark }` (`xAxis`, `yAxis`, `insights`, `filters`, `dataset`), `{ verb: "goTo", x }` (`{ number }` or `{ category }`) and `{ verb: "findValue", value }`. It sends a `cursor` event with origin `nav` for every verb, also one that kept the cursor.
* `nav_where` announces "where am I" (keyboard §6, A11Y-07) and replies `announce`. The cursor does not move, and no `cursor` event is sent.
* `nav_query { query }` answers a question of the query menu about the cursor's series (keyboard §7), as a response announcement, and replies `announce`. `query` is tagged by `query`: `summary`, `minimum`, `maximum`, `range` or `{ query: "valueAt", x }` (the B03 subset; the statistics join with ECHOMETRIC). The targets are found on a copy of the cursor, so it does not move, and no `cursor` event is sent. Added 2026-11-01, additive. Since 2026-12-28 it takes an optional `series` ("Checks").
  * **Statistics (2026-12-06, C05-T06):** `query` may also be `mean`, `median`, `mode`, `standardDeviation`, `sum` or `count`.
    * **Scope:** the series the cursor is in. Each of its points gives its row, its value and whether it is an estimate (03 §4).
    * **Computation:** ECHOMETRIC computes the statistic (`sonarithm::query::answer`, IEEE sums in row order), citing the median's middle rows and the mode's ties.
    * **Mode:** only a nominal or ordinal field has one. A quantitative, temporal or untyped field is continuous, and its mode is "not meaningful for continuous values"; discrete values that never repeat have none either.
    * **Wording:** AUDAXIS words the answer in the series' units, with how many of the values are estimates when any are. A count says how many rows are missing, also when all of them are.
    * **The reply is unchanged** (`announce`), and the cursor does not move.
* Each fails with `SNR-APP-090` when no compiled Score has a navigation tree.

**`NavResult`.** `{ cursor, outcome, edge, reason, included, earcon, highlight, cue, announced }`:

* `cursor` is the `CursorState` the `cursor` event carried.
* `outcome` is `moved`, `boundary`, `invalid`, `describe` (Enter on a point) or `toggled` (Enter on a filter).
* `edge` (`first`, `last`, `top`, `bottom`), `reason` (such as `oneSeries`, `noInsights`, `notHere`) and `included` belong to a boundary, an invalid verb and a toggle.
* `earcon` is the outcome's earcon ID, such as `E-BOUNDARY` (A11Y-08). `highlight` is the node's x span.
* `cue` says whether the move played the point's cue: `false` off a point, with sonification off, during playback (the transport drops the cue) or when no output could open.
* `announced` says whether an announcement was queued. Its text goes out on the `announcements` channel only, never in the reply, so nothing is spoken twice. Explorer moves are announced, as plot moves are (INFER, OD-30).

**`CursorState`, widened.** `node` may be any node of the navigation tree, not only a point. `path` levels add `axes`, `axis`, `insights`, `insightGroup`, `insight`, `filters` and `filter`; a group's label is empty. A reader that meets a level it does not know shows the label alone. `excluded` lists `{ node, label }` for each series a filter took out.

**Filters and playback (keyboard §3).** A filter takes its series out of playback and view.

* The transport plays a copy of the compiled Score with the excluded series' tracks removed and nothing else changed: the header, the markers and every other track are the compiled Score's own, bit for bit (tested). It is still the compiler's Score IR (ADR-0005); nothing new synthesizes sound, and nothing changes on the audio thread.
  *Amendment (2026-12-26, approved by the coordinator under the owner's delegation; in effect since C05-T14, 2026-12-26).* The first sentence becomes: the transport plays a copy of the compiled Score with the excluded series' tracks, markers and insight cues removed; the header and every other track are the compiled Score's own, bit for bit. The insight cues are rebuilt from the markers that remain, by the function the compile uses ([RFC-0009](../rfcs/0009-echometric-insights-in-the-score.md) §3). `TransportState.excludedTracks` still lists only data tracks, and there is no new field.
* Loading it pauses playback, which never continues on its own (A11Y-15).
* The exclusion is recorded where it applies, so what is playing is never taken for the canonical Score: `CursorState.excluded` in the session, and `TransportState.excludedTracks` (the removed track IDs, empty when the compiled Score plays as it is) in the transport. *Amended 2026-12-26 ("Listen live", approved by the coordinator under the owner's delegation):* starting to listen to a live stream clears the exclusions, because a filter belongs to the Score it was set on, and a stream's track can have the same name. While a stream is heard, every explorer move is invalid (`reason: "liveMonitoring"`, `E-INVALID`) and announced, and `nav_where` and `nav_query` announce the same: the tree is that of the Score before.
* Exports render the whole compiled Score: the filter is session state, not part of the spec or the project. While a series is excluded, starting an export announces "Export includes all series; exclusions apply to playback only" (`announce-export-all-series`), until the export dialog (B05-T05) says it. A spec-level filter can follow with `spec_apply` (B05-T01).

**Point cue (A11Y-10, A11Y-20).** A move onto a point plays the point's cue, then speaks: from the table, the plot or the explorer. The cue is the point's own note in the compiled Score (pitch, level, pan and the track's instrument; sound-design §3.2), played on the render graph's live cue voices. It is not played during playback (keyboard §9.2 item 3) or with sonification off. The output opens on the first cue and stays open until a load or a device change. `NavResult.cue` (added 2026-11-01, additive) says whether the cue played. Speech waits for the cue as heard: the output latency (the device's calibrated one, else the backend's report) plus the cue's length (#513 review; by ear on HW-01 is TODO(verify)). The key-to-onset budget of 50 ms p95 is TODO(verify) on HW-01.

#### Modality toggles

> Amended 2026-11-01, B03-T09: `modality_toggle`, `choices_reset`, `Settings.choices`, `AnnouncementInfo.muted` and `TransportState.muted` added, approved by the coordinator, additive.

**The explicit-UI-action layer (12 §3, ADR-0020 §3).** The explorer's toggles (keyboard §5.5) write the top layer of the effective interaction preferences, above the profile and the project, never the base settings, so no profile overrides them later. The layer is saved in the user settings as `Settings.choices` (`{ verbosity?, speech?, sonification?, braille?, visual? }`, each unset meaning "as the lower layers have it"), so it survives a restart (A11Y-10). `settings_effective` reports a chosen value with layer `session`.

* `modality_toggle { modality }` flips the effective value of `speech`, `sonification`, `braille` or `visual`, or switches `verbosity` between terse and verbose, and replies `effective`.
* `choices_reset` clears `Settings.choices`, back to the profile's values, and replies `effective`.
* Each change is announced with `E-MODE`. "Speech off" is queued before speech goes off, and "Speech on" after it is back, so the change is always heard.

**What each one does.** Speech off: announcements still go out on the `announcements` channel, for the log, with `muted: true`, and the UI does not speak them. They take the same path through the speech queue as spoken ones (supersession, holding during cues and playback, history-only items), so the log holds exactly what would have been spoken; a muted one neither pauses nor ducks playback, and R repeats it. An announcement is also `muted` when it repeats an alarm that is still on (keyboard §9.1): it is shown and logged, not spoken. The alarm's first announcement is never muted. So is a hidden stream's notice (`stream_hide`). R does not repeat either of these. Errors and alarms are never muted (INFER, OD-30): a design choice for safety, with no cited rule; the queue policy only says errors are never dropped (keyboard §9.1). Sonification off: the master is silent and `TransportState.muted` is `true`. Braille off: the braille line is empty. Visual off: the UI hides the plot's cursor highlight. The verbosity is the composer's.

**No lockout (INFER, OD-30).** A toggle that would leave speech, sonification and braille all off is refused with `SNR-APP-094`, and the refusal is announced as an error, so it is heard whatever is off. Nothing changes. A blind listener cannot silence the app by accident; the screen-reader walkthrough checks it.

*Every other way there (2026-12-27, B05-T10; approved by the coordinator under the owner's delegation).* `profile_activate`, `profile_save` of the active or the project's profile, `choices_reset` and `settings_set` are refused in the same way when they would turn the last of the three off, and the refusal says what to do first. A project that is opened, a settings file edited by hand and the state at the start cannot be refused: speech then stays on, `settings_effective` shows it with the layer `default`, and the notice `speech_kept` says so once. Speech that stays on for this reason does not go off when another output comes back; only its own toggle turns it off.

#### Spec effective values

> Amended 2026-11-26, B05-T02: `spec_effective` and the `spec_effective` reply added, approved by the coordinator, additive (as `cursor_set`). `PROTOCOL_VERSION` stays 1 (§5).

**Why.** The inspector shows what will sound, including the defaults a spec does not write: the pitch range (SDR-08), the pitch space (SDR-09), polarity from the concept (SDR-12..14), the pace (SDR-19) and the context cues (SDR-16..18). Copying those defaults into the UI would duplicate research defaults without their rule IDs (AGENTS rule 5), so the app core reports them.

* `spec_effective` (no arguments) replies `spec_effective { text, defaults, migrated, diagnostics, concepts, channels }`. It changes nothing; the UI asks again after every reply that changes the spec. No event is added.
* `text` is the session's spec with every data-independent default written in, in canonical form, from `sonarithm_spec::prepare::effective`: the same migration, parse and `apply_defaults` a compile runs, so compiling `text` gives the same spec hash and Score as compiling the spec (a test checks it). It does not validate, so a spec being edited has effective values too. `null` before a spec is set, or when the text is not a spec; `diagnostics` then says why.
* `defaults` lists each value that came from a default as `{ pointer, rules }`, from its `SNR-SPEC-080` diagnostic, so the inspector can say "Default (SDR-08)". Writing a value there with `spec_apply` adds the key; removing the key goes back to the default.
* `migrated` is `true` when the spec was read from an older version in memory. Its pointers then differ from the session text's, so an inspector shows it but does not patch it.
* `channels` gives each channel's limits from the validator's own table (`sonarithm_spec::validate::channel_limits`): `{ channel, units, plain, min, max, minExclusive, integer }`, in the base unit (Hz, s, dB or plain), so the inspector states a range ("20 to 20000 Hz") without copying it.
* `concepts` is NUMISONA's concept table, by name: `{ id, polarity, autoPolarity, flagged, rules }`, where `polarity` is the table's direction (`positive`, `negative`, `avoid`, `unknown`) and `autoPolarity` what `polarity: "auto"` gives (`positive` or `negative`).

#### Musical settings

> Amended 2026-12-28, C04-T09: `music_scales`, `instrument_preview` and `SpecEffective.instruments` added, additive. `PROTOCOL_VERSION` stays 1 (§5).

* `spec_effective` also gives `instruments`: `{ name, kind, rules, proposal, default }` for each preset of AXONOTE's library, then for each instrument the spec defines. `kind` is `library`, or the kind of the definition, such as `soundfont`. `proposal` is `true` for a sound that no rule backs yet. A preset that a definition of the same name hides is listed once, as the definition.
* `music_scales { track, tonic }` replies `music_scales { lowHz, highHz, scales, current }`. It says what each of the 14 modes on `tonic` costs in the pitch range of the track, before one is chosen, and what the spec's own scale costs (SDR-10). It changes nothing. Each `ScaleInfo` has `{ name, pitches, largestShiftCents, sameWithin }`:
  * `pitches` is how many different pitches are left; 0 means that none lies in the range, and the pitches stay as they are.
  * `largestShiftCents` counts the ends of the range, where a pitch can move further than half a step.
  * `sameWithin` is the part of the range (0 to 1) within which two values can get the same pitch. It is `null` unless the scale of the channel is linear and its space logarithmic frequency, since no one number holds otherwise.
* The range is the compiler's, with the profile's value where the spec has none. A tuning in the spec counts.
* `instrument_preview { track }` plays three notes as the track will play them: its instrument, its pitch range and its scale. It replies `instrument_preview { played, reason, diagnostics }`, where `reason` is `playing`, `live`, `sonification_off` or `no_output`. `diagnostics` has what differs from the spec, such as a SoundFont that could not be read. The phrase is compiled from a spec of three values, so its sound comes from a Score like any other. A UI sends the command only when somebody asks for the sound (A11Y-15).
* The transport stays as it is, in its place. A second preview takes the place of the first, Pause, Stop and `stop_all` fade it out, and any other sound ends it. Speech waits for its end, as after a point cue (A11Y-20).
* The three notes, low, middle and high at four a second, take less than the 1 s of HS-04 ([sound-design §12](../design/sound-design.md)). They are a proposal (INFER) until HP-21.

#### Live output

> Amended 2026-12-28, C04-T09b, approved by the coordinator under the owner's delegation, additive. `PROTOCOL_VERSION` stays 1 (§5).

The desktop app can send the notes of a compiled Score to other programs while it plays: as MIDI to a port of this computer, or as OSC over UDP to an address. `sonarithm-axonote-live` does the sending.

**Nothing is opened without a person's explicit choice (AGENTS rule 9, [ADR-0012](0012-privacy-and-telemetry.md)).**

* A port or a socket is opened in one place only, `live_output_open`, and only with the token of the newest `live_output_offer`. The token works once. A newer offer makes an older one void.
* `live_output_offer` reads only the text it is given. It opens nothing, sends nothing and looks up no host name.
* No spec, project, profile or setting names an output, and none is remembered. After a restart nothing is sent.
* `live_output_open` sends no note by itself. MIDI gets the bend range of its channels then; notes go out only while the sound plays.
* Opening another project, or a new one, closes every output.
* The consent to send over the network is for the data that sounds when it is given. A Score of other data ends it, however that data came, before a note of it goes out; so does "Close data" for the data that sounds. What counts as the same data is what keeps the playhead's place (F-327): another mapping or filter of it does. If nothing was compiled yet, the first Score counts, and the question says so. A file that is only opened changes nothing that is sent. Loopback and MIDI stay open in these cases.
* While an output is open, the Status region shows it in words, with a button that ends it, also when sonification is off.

**Commands**

* `live_outputs { ports }` replies `live_outputs { outputs, ports, portsError }`. `outputs` are the open ones. With `ports: true` it also lists the names of the MIDI ports, which asks the system's MIDI service and opens no port. Without it, `ports` is `null` and the MIDI service is not touched; the UI asks for them only while the dialog is open. If the service cannot be reached, `ports` is `null` and `portsError` says why.
* `live_output_offer { target }` replies `live_output_offer { token, target, network }`. `target` is one of:
  * `{ kind: "midi", port, name }`: the port's place in the list and its name;
  * `{ kind: "osc", address }`: an IP address and a port, such as `127.0.0.1:57120`, or `localhost:57120`, which is taken as 127.0.0.1.

  The reply has the address as it was understood. `network` is `false` only for this computer's own loopback addresses (127.0.0.0/8, `::1`, and the first written as IPv6), so that the question can say "over the network" for every other one. Anything else as an address, port 0, and an address that reaches no computer or many (0.0.0.0, multicast, 255.255.255.255, and their IPv6 counterparts) is refused with `SNR-APP-110`. The broadcast address of a single network cannot be told from its text; the socket never gets the option to broadcast, so the system refuses it, and the refusal says so in plain words.
* `live_output_open { token }` opens it and replies `live_outputs`. For OSC the UI sends it only from the question's "Start sending"; for MIDI from the button with the chosen port. Refused with `SNR-APP-111` when the token was used or is void, when an output of that kind is open already, or when it cannot be opened. If the port at that place no longer has that name, it is not opened: the list has changed. A Score with more than 15 notes at once is refused for MIDI with `SNR-ENG-520` before the port is opened.
* `live_output_close { kind }` closes the MIDI or the OSC output, or both with `null`, after ending the notes that sound. It replies `live_outputs`. Closing what is not open is no error.

**Event** `live_output_closed { kind, reason, error }`, on the `app` channel, when an output closes without that command. The app core says each of them once. `error` has a code and a message. `reason` is:

* `failed`: it broke off, such as a device that was unplugged. The sound here goes on.
* `too_many_notes`: the Score that was just compiled has more than 15 notes at once, which MIDI cannot play (`SNR-ENG-520`). An OSC output stays.
* `other_data`: another project was opened, or for an address on the network, the data is no longer the data that the person agreed to send.

**What is sent**

* The notes and glides that play here, without the series that a filter took out. The ticks and the reference tone are among them, as tracks of their own. They follow the transport: play, pause, seek, loop and speed. Pause, stop, "Stop all audio" and closing the window end the notes that sound.
* The volume and "Sonification off" do not change it, so that somebody can listen in the other program alone. The dialog says that the volume does not reach the other program.
* Not sent: speech, point cues, an instrument preview, and a live stream while it is listened to (C04-T12).
* The transport's control thread sends, never the audio thread.

**Privacy.** The name of a port and an address are in replies to the dialog only. They are in no event, error, announcement, log, project or setting: "MIDI output started."

#### Mode changes

> Amended 2026-12-06, B05-T06: mode-change announcements added, approved by the coordinator, additive. No command or type is added; `PROTOCOL_VERSION` stays 1 (§5).

* The mode is the spec's `mode` (absent means `analysis`, SDR-36), so changing it is an ordinary, undoable spec edit: the desktop UI sends `spec_apply` with `[{ op: "add", path: "/mode", value }]` and the label "Set Mode".
* Whenever an edit changes the session spec's mode (`spec_apply`, `spec_set`, `spec_quick` since 2026-12-26, `history_undo`, `history_redo`), the app core sends a status announcement with `E-MODE` on the `announcements` channel, so it is spoken, shown and logged like the modality toggles. Setting the first spec, or an edit that leaves the mode as it was, says nothing.
* Speech is the terse or the verbose form, by the effective verbosity; the display, which the log keeps, is always the verbose form (`announce-mode-changed`, `announce-mode-changed-verbose`). The verbose presentation form says pitch is quantized only when the spec sets `music.quantize`, the only case in which the compiler quantizes (C04-T02); otherwise it claims nothing about quantization.

#### Export overwrite

> Amended 2026-12-06, B05-T05: `ExportRequest.overwrite` and `SNR-APP-023` added, approved by the coordinator, additive (ADR-0033 amendment). `PROTOCOL_VERSION` stays 1 (§5).

* `export_render { options: { path, sampleRate?, cues, preserveLevel, overwrite } }`: `overwrite` defaults to `true`, so a request without it behaves as before.
* With `overwrite: false` and a file already at the path, the request fails with `SNR-APP-023` and the message "<name> already exists.", with the file's name only (§7). No job is created. The desktop UI sends `false` only when it added the file's extension after the save dialog (ADR-0033).

#### Braille

> Amended 2026-11-01, B03-T10: `braille_route`, the `braille` origin, `CursorState.braille` and the `braille` settings added, approved by the coordinator, additive.

**The same cursor (A11Y-10).** With braille output on (the effective `modalities.braille`), every `cursor` event carries `braille: BrailleState | null` for the cursor's node:

* `mode`: `"review"` or `"sparkline"`. It says what `text` is: in sparkline mode, a node that is not a point shows its review line, with `mode: "review"`.
* `text`: the review line (the composer's parts in symbol form, in the listener's terse order with the position added; whole parts only, the value and its provenance qualifier always kept, a "…" for parts left out) or the sparkline (one 8-dot cell per point of the cursor's segment, U+2800 to U+28FF; MAIDR's four heights; a blank cell for a missing value) (keyboard §10; A11Y-21).
* `caret`: the cell of the cursor's point in a sparkline, 0 in review mode.
* `cells`: the display's cell count from the settings, or `null` when nothing is fitted and the screen reader pans.

The UI shows `text` in a read-only text field, with the caret at `caret` (keyboard §14). A routing-key press sends `braille_route { cell }`, the caret's cell. A screen reader moves the caret for a routing key through the accessibility API, with no key event, so the field listens for `selectionchange` and sends the caret's new cell (B03-T10, Lane U). On a sparkline it moves the one cursor to the point under the cell with origin `"braille"` and replies `cursor`. Elsewhere (review mode, past the last cell, no compiled Score) the cursor stays and the reply is where it is. A `braille` move is not announced, as for the table: the display and the screen reader already show the field (INFER, OD-30).

**Settings.** `settings.braille = { mode: "review" | "sparkline", cells?: number }` holds Shift+B's mode and the display's cell count, which a web page cannot read. They are app settings, not profile fields: they belong to the user's device. `cells: 0` is refused (`SNR-APP-013`). Files without `braille` read the defaults (review, no cell count).

#### Relinking linked data

> Amended 2026-11-26, RFC-0008 §6: `dataset_relink_check`, `dataset_relink`, the `relink_check` and `relinked` replies and `SNR-APP-095` added, approved by the coordinator under the owner's delegation (wording and spelling per RFC-0008 §11), additive. The Rust side lands first; the dialog is the UI's (Lane U).

**Why.** A linked dataset that a project cannot verify opens as unavailable (`SNR-APP-034`, RFC-0002 §4). Under RFC-0008 that includes every link saved by a build before it: such an entry records no size or SHA-256 of the file, so a changed file and a new fingerprint scheme look the same. A row count alone never reopens it, because a same-length file with other values would compile silently, and a listener without the visual would hear wrong data. The user checks the file and relinks it explicitly.

**Which datasets.** The unavailable datasets in the `project` reply's `datasets` (`linked: true`, `available: false`). The UI offers **Check and relink this file** for each of them, in the dataset's actions in the Project region and in the command palette; it does not need to know why the dataset is unavailable before asking.

**Commands.**

* `dataset_relink_check { id }` reads the linked file again under RFC-0002 §4's rules and limits, and replies `relink_check { name, rows, recordedRows, reason }`:
  * `name` is the file name alone, never a path;
  * `rows` is the file's row count now, and `recordedRows` the count the project recorded;
  * `reason` is `"olderBuild"` when the project was saved before RFC-0008 (scheme 1, nothing to verify against), `"changed"` when its recorded size and SHA-256 no longer match, `"readDifferently"` when they match and this version reads another table from the file, or `"unchanged"` when they match and the table is the same, such as a file that was missing and is back (the last two amended 2026-12-26, RFC-0008 §13 and §14).
  * Nothing else sees the data: it is not shown, analysed, compiled or kept. The session does not change, and no event is sent.
* `dataset_relink { id }` reads the file once more, so a file changed between the check and the relink is what gets linked, and makes the dataset available. It replies `relinked { dataset, project }`: `dataset` is the `DatasetSummary` `dataset_open` gives (its `rows` is the row count now), and `project` the `ProjectSummary`, with `unsaved: true` and the dataset available. The dataset's entry now holds the file's size, SHA-256 and scheme-2 fingerprint, which the next save records. It announces "`{file}` is relinked. Save the project to keep it, or close without saving to undo." (`announce-dataset-relinked`) on the `announcements` channel.
* **Errors.** An unknown `id` is `SNR-APP-002`. A dataset that is available, or not linked, is `SNR-APP-095` ("There is nothing to relink"). A file that cannot be read under §4 is `SNR-APP-034`, with the wording of the warning a project open gives for it (for example "The linked data `prices.csv` is missing, so it is unavailable."); the link is followed from the folder it was read in, so an unsaved recovery can be relinked too (amended 2026-12-26, RFC-0002 §15).

**The dialog (UI).** RFC-0008 §6 fixes its wording; the strings are the catalogue's source text.

* After `dataset_relink_check`, a modal dialog opens. Its title and description are announced when it opens, and focus starts on **Cancel**:
  * title: "Relink `{name}`?";
  * description: "{lead} It has {rows} rows now; the project recorded {recordedRows}. If you relink it, SONARITHM uses the file as it is now. Relinking changes the project: save it to keep the link, or close it without saving to undo." When `rows` differs from `recordedRows`, it adds: "The number of rows has changed." `{lead}` says why, by `reason` (amended 2026-12-26, RFC-0008 §12):
    * `{lead}` for `olderBuild`: "This data could not be verified against the project: the project has no record of the file's contents to compare it with.";
    * `{lead}` for `changed`: "This file has changed since the project was saved.";
    * `{lead}` for `readDifferently`: "This file has not changed since the project was saved, but this version of SONARITHM reads it differently." (RFC-0008 §13);
    * for `unchanged` the whole description is: "This file is back, and it has not changed since the project was saved. It has {rows} rows. If you relink it, SONARITHM uses the file again. Save the project to keep the link, or close it without saving to undo." (RFC-0008 §14);
  * buttons: **Relink** (sends `dataset_relink`) and **Cancel**.
* **Cancel** and Escape close the dialog, send nothing and announce nothing more. Focus returns to the action.
* A refused check shows its `IpcError` message in the Status region, like other dataset errors, and opens no dialog.

**Undo.** `dataset_relink` is not on the history, as `dataset_open` and `dataset_close` are not: undo and redo restore the spec and corrections only (OD-32, decided 2026-11-26; RFC-0008 §11). The safety net is that the reply's `project` has `unsaved: true`, so closing the project without saving reverts the relink, and the dialog and the announcement say so. If dataset changes join the history later, relinking joins it too. Closing a chart takes its corrections' edits out of the history, since there is nothing left to restore; the other edits keep their order (F-303).

#### Raster calibration

> Amended 2026-11-26, C02-T10: `chart_raster_open`, `chart_calibration_check`, `chart_calibration_apply` and `chart_raster_close`, the `raster_chart`, `calibration_check` and `raster_closed` replies and `SNR-APP-096` added, approved by the coordinator under the owner's delegation, additive. `PROTOCOL_VERSION` stays 1 (§5).

**Why.** A PNG or JPEG chart is read only through a calibration: anchors a person enters on each axis, a pixel and the value it stands for (RFC-0004 §5, 10 §3.1; `SNR-ENG-328` without one). So a chart image is not opened like other data. It is held in a session while the user calibrates it, and read when they apply the calibration.

**Commands.**

* `chart_raster_open { path }` replies `raster_chart { id, name, widthPx, heightPx, image, plotArea }`.
  * **The file:** a regular file named `.png`, `.jpg` or `.jpeg`, at most 20 MiB.
  * **Decoding:** PLOTSONA decodes it under its raster pixel and work budgets, so bytes no chart format starts with (`SNR-ENG-300`), a decompression bomb (`306`), or another chart format or an undecodable image (`327`) is refused before anything is encoded or kept.
  * **`image`:** a `data:` URL of the bytes as they are. The CSP's `img-src data:` allows it. Its media type comes from the bytes' signature, never from the extension. Base64 makes a 20 MiB image a reply of about 27 MB.
  * **`plotArea`:** the area the axis lines bound (C02-T02), or `null`.
  * Nothing is extracted yet.
* `chart_calibration_check { id, calibration, at?, have? }` replies `calibration_check { diagnostics, x, y, valueAt, values }`.
  * **The fit:** each axis with two anchors or more is fitted with C01-T04's core and checked (10 §3.1).
  * **`x` and `y`:** `{ anchors, residual, confidence }`, or `null` while an axis has fewer than two anchors or is refused.
  * **`diagnostics`:** say why an axis is refused (`SNR-ENG-320` to `322`) and give a fitting axis's warnings (`SNR-ENG-323`, `325`). With `area: "detected"`, `SNR-ENG-330` warns when anchors lie outside the detected plot area (#516).
  * **`valueAt`:** the values at pixel position `at`, each once its axis fits: a number, or the ISO date or category label as text.
  * **`values`:** `{ x, y }`. Each fitted axis gives `{ fit, values }`, or `null` while it does not fit.
    * **What it holds:** the axis's value at every pixel column (x) or row (y), at the pixel's centre.
    * **Why:** the dialog looks a crosshair step's value up in it, so the slider says the step and its value together and never changes its text afterwards (#517 review).
    * **Once per fit:** `fit` is a key of the axis's scale and anchors. The request's `have: { x?, y? }` names the fit keys whose values the dialog already holds, and an axis whose fit matches comes back with `values: null`. So a check that changes one axis resends only that axis. The app core keeps no record of what it sent: a dialog that lost its values, or a second dialog, simply does not send `have`.
    * **The cap:** at most 10 000 pixels along an axis, the image's width for x and its height for y. A longer axis gives `null`, and the slider then says the pixel alone. At the cap, one axis is 10 000 numbers (about 200 kB of JSON) or 10 000 ISO dates or labels (about 260 kB for dates).
  * **Dates and labels are read in Rust.** The UI sends an anchor's text as typed and never parses a date.
  * Nothing is extracted.
* `chart_calibration_apply { id, calibration }` replies `dataset`, as `dataset_open` does.
  * **The read:** the chart is read through the calibration (both axes need two anchors). The extraction summary (`SNR-ENG-385`) and its checks come back in the diagnostics, as for any chart.
  * **The area read** is always a box the app core gives the extraction, never left to detection: `plotArea` when the dialog sends one, else the `area` chosen. A detected area the anchors contradict is never used silently (#516).
  * **The correction document** keeps the calibration, so `corrections_apply` reads the chart again through it (C02-T11), and `corrections_export` carries it.
  * **Projects:** the dataset is embedded, not linked.
  * **A refused read** is an `IpcError` with PLOTSONA's code.
  * The session ends.
* `chart_raster_close { id }` replies `raster_closed { id }` and ends a session the user cancelled.
* `calibration` is `{ plotArea?, area?, x: { kind, anchors }, y: { kind, anchors } }`.
  * `area` is the area read when `plotArea` is absent, and an absent `area` means `anchors`:
    * `anchors` (the default): the box the anchors span, widened as the extraction widens it;
    * `detected`: the plot area the axis lines bound (refused when none was found);
    * `image`: the whole image.
  * The correction document keeps the box that was read, so a re-read reads the same area. A stored calibration with no plot area (an older document, or an imported file) is read through the anchors' area (RFC-0005 §2 note).
  * `kind` is `linear`, `log`, `date` or `category` (x only).
  * An anchor is `{ at: [x, y], value }`, in pixels with y down and a pixel's centre at `i + 0.5`.
  * It is the spec's `data.source.calibration` without `axes`, and an axis may have fewer than two anchors while it is being entered.

**Sessions.** At most four are open. A fifth `chart_raster_open` ends the oldest instead of refusing, so a dialog that failed to close its session never blocks the next image. Any later call naming an ended session is `SNR-APP-096`, and so is a call after `apply` or `close`. Sessions are numbered; nothing reads a clock.

**Errors.** Errors, diagnostics and logs name the file alone, never its folder (rule 9).

**Check traffic.** The UI sends `chart_calibration_check` when the anchors, scales or area change, never for a crosshair step: `values` gives every pixel's value. It sends the newest state only: at most once per animation frame, with no queue, and never while one is in flight. A failed check is shown and said; an ended session (`SNR-APP-096`) says the image has to be opened again. The UI says the checks only when a new check changes them.

**The file's size** is checked before the read, and the read itself stops one byte past 20 MiB, so a file that grew after the check is still refused.

**The dialog (UI; keyboard-and-navigation §5.11).**

* **Opening:** "Open chart image…" (`chart.openImage`, palette, no default key) asks for the file, then calibrates it.
* **The file** is typed as a full path. The window's capability grants no file-system plugin; its one plugin is the dialog plugin, with `dialog:allow-save` (ADR-0033) and, since C01-T13, `dialog:allow-open` for one data or chart file ("Opening files"). The chart-image dialog does not use the open dialog yet. The app core checks the path and never echoes the folder.

#### Chart points and edits

> Amended 2026-12-06, C02-T11: `chart_points` and `chart_point_edit`, the `chart_points` reply, `SNR-APP-097` and `SNR-APP-098` added, approved by the coordinator under the owner's delegation, additive. `PROTOCOL_VERSION` stays 1 (§5).

**Why.** A correction names a point by its stable ID (RFC-0005 §4: `<series>#<index>` as extracted, `+e<n>` for an added point). After corrections, a table row no longer gives that ID, and no point carries its place on a chart image. So the correction view asks the app core for the points, and the app core writes each edit.

**Commands.**

* `chart_points { dataset, offset?, limit?, image? }` replies `chart_points { dataset, total, offset, points, image, editable }`.
  * **The points:** in table order, after corrections. Each is `{ id, row, series, x, y, provenance, confidence, lowest, at }`:
    * `id`, its stable ID;
    * `row`, its table row, for the shared cursor;
    * `x`, a number, or a label or ISO date as text;
    * `provenance` and `confidence`, always sent (rule 7);
    * `lowest`, whether it lies in its series' lowest-confidence stretch: the stretch announcements name, from `sonarithm_core::lowest_confidence_stretch` over the series' estimates, as AUDAXIS computes it (C02-T09; OD-07, a relative rule with no absolute cut-off);
    * `at`, its pixel on the image through the calibration, for a raster chart.
  * **Pages:** `limit` is 500 when absent and at most 2 000; `total` says how many points there are.
  * **`image`:** the raster chart's image, on the first page (`offset` 0) only and only when `image` is not `false`, under the `raster_chart` rules (at most 20 MiB, the media type from the bytes' signature); `null` for a chart read from any other format. The app core encodes it once per open chart and keeps it; the view asks for it once per dataset.
  * **Fitting:** the calibration is fitted once per page, not per point.
  * **`editable`:** false for a reopened project, whose corrections are read-only until the chart file is opened again; it then has no points.
* `chart_point_edit { dataset, edit, label? }` replies `corrections`, as `corrections_apply` does.
  * **`edit`:** `{ op: "move", point, was, y }`, `{ op: "add", series, x, y }` or `{ op: "delete", point, was }`. `was` is the value the user saw (`null` for a gap); when the point's value is no longer that, the edit is refused with `SNR-APP-098` and nothing changes (amended 2026-12-06, the #517 review of C02-T11).
  * **The one write path:** the app core writes the RFC-0005 edit, its `was` guard and `before` taken from the point as last read, and applies it through `corrections_apply`: one undoable edit, re-read at once. An edit that does not apply is in `notApplied` (`SNR-ENG-386`).
  * **Edit IDs** are monotonic for the session: past every `e<n>` the document holds and every one `chart_point_edit` gave out, so an edit undone and another made never share an ID, nor an added point its `+e<n>`. The counter is the app core's, not a key of the correction file (RFC-0005's format is unchanged); a reopened project starts past the highest ID its document holds.
* **The `corrections_changed` event** (`app` channel) `{ dataset }` follows every change of a chart dataset's corrections: an edit, an undo or redo, an import. Views of its points read them again.
  * **Errors:** a point the dataset does not have is `SNR-APP-097`; a point whose value is no longer `was` is `SNR-APP-098`; a read-only document is `SNR-APP-085`.
* **Export and import** are `corrections_export` and `corrections_import`, as before; their paths are typed and checked like every typed path, and errors name the file alone (rule 9).
  * **Never replaced unasked** (amended after the cross-lane review of C02-T11, additive): `corrections_export` gains `overwrite` (default `true`, so existing callers keep their behaviour). The UI sends `false`; an existing file is then refused with `SNR-APP-023` ("corrections.json already exists.") and left as it was. The UI asks in an alert dialog, "corrections.json already exists. Replace it?", with Cancel as the default, as the audio export asks (ADR-0033 amendment), and sends `true` only on Replace.

**A correction compiles the applied spec again (decided by the coordinator under the owner's delegation, 2026-12-26; F-246).** Otherwise Play gives the old value and nothing says so. The app core does not compile by itself: at `corrections_changed` the UI sends `compile`, if the session's spec reads that dataset (`data.source` is `{ "kind": "dataset", "id": … }`). No command or event is added.

* **The applied spec,** never the spec editor's unapplied draft, which stays as it is.
* **Once per burst:** the compile waits until corrections have rested for 600 ms, longer than the usual half second before a held key repeats. Two of these compiles never overlap, and a result that something newer has replaced is neither shown nor said.
* **Play does not wait out the 600 ms:** it runs the waiting compile at once and starts after it, with the corrected values. "Stop all audio" in between wins: playback then does not start (A11Y-15).
* **Playback** pauses and keeps its position, as after any compile on the same data. When it was playing, the UI says so politely, once: "Playback paused to use the corrected values."
* **During live monitoring** (`live` in the `TransportState`) the compile waits, because it would end the monitoring. The UI says politely, once until the compile runs: "Corrections are kept and will be heard after live monitoring stops." One compile follows when it stops, however many corrections there were; Play resumes the monitoring and does not run the compile. The compile after a file is relinked, and the one after a project with a SoundFont is saved to another folder, wait in the same way: "The change is kept and will be heard after live monitoring stops."
* **Another project, or closing:** from the moment the UI asks for another project or closes the window, nothing is compiled for a correction, because the app core's session may already be the next one. A project that opened drops the waiting compile; one that could not be opened leaves it.
* **What else is said:** nothing when it succeeds. New warnings (by code and place, against the last compile that made a Score) are said politely. A failure is said assertively, with its first cause and that playback and exports still have the old values. Both are in the Diagnostics tab when the editor holds the applied text.
* **A spec that no longer fits the data** fails to compile; the correction stays.

**Not here.** An overlay for vector charts (SVG, PDF, Office) would draw the file itself in the webview; that needs its own review (CSP, scripts in SVG) and is a plan follow-up of C02-T11. Retyping a point (`retype`) and edits of several points at once are not commands yet.

#### Opening files

> Amended 2026-12-06, C01-T13: the `dataset` reply's `chartSpec` and the `files_dropped` event added, approved by the coordinator under the owner's delegation, additive. `PROTOCOL_VERSION` stays 1 (§5).

**Why.** The desktop app opens a data or chart file with `dataset_open`, from "Open…" (the OS open dialog, ADR-0033's amendment) or by dropping the file on the window. A chart should open in the explorer with its chart-type template, and only the app core has that template.

* **`chartSpec`** on the `dataset` reply: for a chart, in the reply that opens it (`dataset_open`, `chart_calibration_apply`), the spec that plays it through its chart-type template; `null` for data, for a chart type with no template, and in every other reply (`dataset_list`, `function_open`).
  * **No paths (rule 9):** its data source is the dataset by its ID, `{ "kind": "dataset", "id": "d2" }`, as Quick spec writes it, so no path reaches a saved project, a manifest or a log. A test checks the text has no drive letter or root path.
  * **Applied by the UI,** not by the app core: the UI sends it with `spec_set` (one undoable step) and compiles, so replacing the spec is the user's visible step.
* **The summary is said by the app core:** opening a chart (`dataset_open`, `chart_calibration_apply`) sends its extraction summary (`SNR-ENG-385`'s message) as a status announcement, so it is spoken once and kept in the announcement history (A11Y-24). The UI no longer says it itself. No new event: the `announcements` channel already carries it.
* **The `files_dropped` event** (`app` channel) `{ paths }`: files dropped on the window, in the order the OS gave them. The host forwards Tauri's native drop on the existing subscription, so the webview needs no event permission.
  * **What the UI does with it:** it opens the first path with `dataset_open`, and says "Only one file opens at a time" when there were more.
  * **Names only:** the UI may hold the paths, but shows and says file names alone.
* **Projects** opened through "Open…" or dropped on the window go to `project_open`, after the unsaved-changes question (see Project state, saving and closing below).

#### Project state, saving and closing

> Amended 2026-12-26, B05-T09: approved by the coordinator under the owner's delegation, additive. `PROTOCOL_VERSION` stays 1 (§5). RFC-0002 §15 has the storage and autosave rules behind it.

**Why.** The project UI must know the project's name and whether anything is unsaved, keep the user's choice about their data, and ask before anything is lost. Before this amendment no command read the project without changing something, no event said it had changed, and the window closed without a question.

**State.**

* `project_get` replies `project`. It changes nothing.
* **Event `project_changed { project }`** (`app` channel). After every command the app core compares the `ProjectSummary` with the last one it sent, and sends the new one only when they differ. It is compared on the thread that ran the command, never on the audio path. A command's reply may repeat what the event said; the UI takes the latest.
* `ProjectSummary` gains:
  * `unsavedWork: boolean`: whether closing or replacing the project now would lose something the user made. It is `unsaved`, except that data files opened in a project with no file, no spec, no correction, no calibration, no function and no profile of its own are not work: the files are still where they were. The UI asks its question on `unsavedWork` and shows `unsaved`.
  * `embedsData: boolean | null`: what a save does with data that is new to the project. `true` copies it into the file, `false` links it, `null` means that the user has never chosen.
  * `needsDataChoice: boolean`: whether a save must ask first, because there is data that is new to the project and `embedsData` is `null`.
* `ProjectDatasetInfo` gains `canLink: boolean`: whether the data came from a file that a project can link. Data that did not (a chart read from an image, data recovered from an autosave) is copied into the file whichever choice is made, and the Save as dialog says so. `linked` now says how the dataset is, or will be, stored: it is `false` while the choice is open.

**Saving.**

* `project_save` keeps every dataset stored as it is, also in a project that has both kinds (RFC-0002 §15). Before, it linked everything that came from a file, so Save after "include the data" silently rewrote the file without the data.
* `project_save` never copies or links data that the user was not asked about: with `needsDataChoice` it fails with `SNR-APP-101` and writes nothing. The UI asks the Save as dialog's question once, then sends `project_data_choice { embedData }`, which records the answer for the project and replies `project`, and saves again. The user is not asked where to save, because the project has a file.
* `project_save_as { path, embedData, overwrite }`: `embedData` applies to every dataset; with none, no choice is recorded. `overwrite` defaults to `true`, as in Export overwrite. With `false` and a file already at the path, it fails with `SNR-APP-023`, naming the file alone, and writes nothing. The refusal is made by the write itself, which creates the file only if there is none, so a file that appears between the question and the write is not replaced either. A save that succeeds gives the project the new file's name if its name was "Untitled" or the old file's; any other name is kept (RFC-0002 §15). A save that fails leaves the project's name, file and choice as they were.

**Recovery.** `project_recovery` lists the work of earlier sessions that did not end cleanly, one entry for each, newest first, and never this session's or that of another running copy of the app (RFC-0002 §15). `project_recover { id }` opens it as an unsaved project; `project_discard_recovery` deletes all that it lists. A save and a clean exit leave them alone.

**Closing the window.** The host asks the UI; the app core takes no part, so the window's thread never waits for a command that is running.

* **Event `close_requested`** (`app` channel), sent by the host when the user closes the window. The host keeps the window open.
* **Host command `close_window { step }`**, with its own permission `allow-close-window` for the main window alone:
  * `step: "asking"` is the UI's answer at once, before it looks at anything: it has the request. Someone who is thinking about the question is never timed out.
  * `step: "close"` closes the window. The UI sends it when there is nothing to ask, or after Save or Don't save. Cancel sends nothing.
* **A page that does not answer cannot trap the user.** On Windows the web view is a separate process, so when a page hangs the window's own thread stays healthy and the operating system does not step in. If no `"asking"` has come within 5 s of a request, the next close request closes the window. With no subscriber on the `app` channel, the first one does.
* **A window closed without the UI's `"close"` keeps the work.** Then, and whenever the app ends in another way (signing out, or quitting from the system on macOS), the host has the app core write what is not yet autosaved and keep the autosaves, and the next start offers them. Only `step: "close"` discards them.
* TODO(verify) on a built app: signing out on Windows and Cmd+Q on macOS.

**The window's title** is the page's `document.title`, which the host copies to the window. No command and no permission.

**New, Open and Recover stop live playback**, as `live_stop` does. The transport had left the live session already, so no old Score could play, but its worker went on compiling the replaced project's data about once a second.

#### Settings notices

> Amended 2026-12-26, B01-T08 (F-239, F-286): approved by the coordinator under the owner's delegation, additive. `PROTOCOL_VERSION` stays 1 (§5).

**Why.** When settings were lost, replaced by the defaults or partly refused, the app core said so in an event that nothing read. The notices of the start were sent before any page listened, so a reader alone would have missed them.

* **`settings_notices`** replies `settings_notices { notices: [{ error, notice }] }`: the notices held so far, oldest first. It takes them, so a second call gets an empty list.
* **Until the first `settings_notices`, the app core holds every notice and sends no event.** After it, each notice is a `settings_notice { error, notice }` event on the `app` channel. The UI subscribes first and then sends the command. Commands run one at a time, so each notice comes exactly once.
* The notices are not in the reply to `settings_get`: the host sends that command itself before the page exists, several parts of the UI send it, and the UI sends the reply back in `settings_set`, which refuses unknown fields.
* `error` has the code and a message in English, for a log. `notice` says what happened, and the UI chooses its sentence in `ui.ftl` by its `kind`:

| `kind` | Fields | What happened | Code |
|---|---|---|---|
| `restored` | `kept`, `keptAs` | The settings file was damaged or had values this version cannot use; the last good copy is in use | `SNR-APP-011` |
| `reset` | `kept`, `keptAs` | The same, with no good copy; the defaults are in use | `SNR-APP-011` |
| `newer` | none | The file is from a newer version; the defaults are in use and the file is never written to | `SNR-APP-012` |
| `unreadable` | none | The file could not be read, such as one another program has locked; the defaults are in use for this session and the file is left alone | `SNR-APP-011` |
| `keys_refused` | `source` (`settings` or `profile`), `commands` | These commands lost their own keys, which are reserved | `SNR-APP-091` |
| `project_keys` | none | A project's profile sets keys, which are never applied | `SNR-APP-092` |
| `speech_kept` | `project` | A project (`true`), or the user's settings and profile, turn speech, sonification and braille all off, so speech stays on | `SNR-APP-094` |
| `not_saved` | none | The settings could not be written | `SNR-APP-010` |

**As the UI shows them (2026-12-26).** Every kind but `project_keys`, and `speech_kept` of a project, is about the user's own settings: it is an error, spoken with speech off too, and stays in the Status region under "Notices about your settings" until its Dismiss button is pressed. `project_keys` is a status text: said and logged, not shown. The commands in `keys_refused` are named as the app names them. The reader belongs to the connection, not to a component (`src/settings/notices.ts`), so a component that mounts twice loses nothing.

**The kept copy.** A settings file that cannot be used is copied before anything replaces it: to `settings.damaged.json` in the same folder, then `settings.damaged-2.json` up to `-5`. Each copy is written in full and read back before it gets its name. The same bytes are kept once, and with five copies a new one replaces the last, so the first survives. `keptAs` is the copy's file name, never its folder (§7), or `null` when `kept` is `false`; then the file has not been replaced, and each save tries the copy again first. A file that cannot be read is tried again for up to 450 ms.

**Changes that cannot be saved apply for the session.** `settings_set`, `device_select`, `modality_toggle`, `choices_reset`, `profile_activate` and `profile_flip_polarity` used to fail when the settings file could not be written, so with a newer file on disk nobody could turn speech off. They now take effect until the app closes, and refuse only values that cannot be used. That changes will not last is said once: by `restored` or `reset` with `kept: false`, `newer` or `unreadable` at the start, or else by `not_saved` at the first change that could not be saved. It is said again only after a save has worked in between.

#### Listen live

What a person needs to hear a stream: the app core reads its rows, suggests a first sound, writes the spec and starts it. Approved by the coordinator on 2026-12-26 with the "Listen live" design and B05's review; every number here is a proposal until the listening check (HP-21).

* `stream_fields { id }` replies `stream_fields { id, rows, rowsPerS, fields, suggested }`. Each field has its `kind`, the `range` of its numbers so far, the `domain` to start with (below), and `time`: whether it can be the time, which is a number in seconds that only rises, by 0.5 to 2 for each second in which rows come. `suggested` is the first numeric field that moves both ways, along the first time field. The fields come in the order of the stream's first message. A field that has not changed yet is suggested only when no field but the time has changed (amended 2026-12-27 for C05-T15, approved by the coordinator). It is `null` until rows have come for 2 seconds, or for 10 seconds after the first row of a slow stream, because the first row cannot tell a time from a value. The rate is measured over the last 30 seconds, only while the stream is connected.
  * **`domain`** is `range` without lone extremes, with room while the rows are young, rounded outwards (2026-12-26, F-311 and F-312; INFER, approved by the coordinator under delegation). A value more than 3 interquartile ranges outside the middle half is left out when it is the only one or such values are at most 5% of all. With fewer than 10 values, or when most are equal, nothing is left out. While the rows span less than 10 seconds there is a quarter of the width as room on each side, but none beyond zero for a field without a value there. The setup says when values that came are outside.
* `spec_live { stream, sound }` replies `spec`: one undoable edit, neither compiled nor played, and its mode change is not announced, because listening says what starts. `sound` is `{ y, time, domain, events, mark }`. `mark` (`"tone"` or `"glide"`, optional; 2026-12-27, approved by the coordinator under delegation, additive) is how the value is heard: single notes or one continuous sound (SDR-38). Omitted, the app core chooses it: the mark of the session's spec when that plays this value of the stream already, else the profile's preference, else single notes up to 8 rows a second and a continuous sound above (SDR-19). `suggested.mark` holds that choice, so the setup starts with it. For a stream that the session's spec plays already, `suggested` also has the value, the time and the chimes of that spec, and the `domain` of what has come, so a setup that is opened for a better range loses no choice. A spec that the setup cannot show, with several tracks or another mark, gives the suggestion as for any stream. `sound: null` keeps the sound of the session's spec, which must play a stream (`SNR-APP-073`), and changes only its source.
  * The spec has a fixed domain, so a value keeps its pitch while the window moves; the pace of the time field, else of the measured rate; mode `monitoring` with no ticks, reference tone or legend; a window of 30 seconds.
  * **Privacy (rule 9):** its source is what the stream list shows: a file's name alone, a URL without user name, password, query or fragment. `live_start` takes the stream by its ID, so the full address is never needed. The consent prompt still shows the query.
* `StreamInfo.playable` says whether the session's spec plays that stream: the same transport, target and topic, as the list shows them, and a pace that has a fixed place for new rows. It follows the spec, so it changes without a stream event; the UI reads the list again. `quiet` says that no row has come for a while, although the stream is connected: for three times the usual gap between its rows, at least 10 seconds and at most 5 minutes. The usual gap is the median of the newest 5; with fewer than 2 it is 10 seconds. The time around a pause or a lost connection is no gap. All of this is INFER (2026-12-26, approved by the coordinator under delegation).
* `live_start { stream, play }`. With `play` the sound starts with the first window: until then the transport is `playing` with `liveWaiting`, so Pause, Stop and Stop all audio cancel it (A11Y-15).
  * **What was loaded is unloaded** at once, with its filters, speed and loop. `live` is true from the reply on, also while waiting.
  * "Listening live to X, about 2 seconds behind." is said just before the first sound, which waits for it, up to 4 seconds (INFER). With speech off it does not wait. If a filter was on, it adds "Filters are off."
  * The app core also says that it waits for data, that no new data comes (once, when the stream is `quiet`), that listening ended, and why a window cannot be played (an error, once for each problem, besides the `live_notice` event).
* **No row is left out** (F-313). When the playhead is more than 4 s behind the newest data, as after a burst of rows, a stall of the machine or an output whose clock is slow, it passes over silence and otherwise plays 1.5 times as fast until it is 2 s behind. When it is less than 0.5 s behind as a new window comes, it plays at half speed until it is 2 s behind, so that nothing is played twice. `TransportState.speed` shows it, and a clock anchor is sent with each change. The numbers are INFER. Rows are still lost when they leave the window before their turn, which takes a delay as long as the window, 30 seconds by default, or as long as the time between two rows of a slow sensor, whose window holds one row. The app core says so once for a listening, with a `live_notice` (`SNR-APP-104`). After a pause the sound goes on at the newest data, as before.
* **Values outside the range that is heard** all sound as the same note. The app core says so once for each end, track and listening, with a `live_notice` (`SNR-APP-103`): when at least 10% of the newest values, and 3 of them, are outside at that end, after 10 rows and 10 seconds (F-311, INFER). The newest are those of the window, or 10 of a slow sensor. It names the command for a new setup, but only if most of those values are inside the range that the setup would suggest now. The range itself never changes while it is heard. Only tracks with a written `[low, high]` domain are judged, and none of a spec with a filter on the track or a transform.
* These two messages are spoken politely while the sound plays, which is ducked, at least 20 seconds apart (keyboard §9.2 item 3). Both stay beside the stream until the listening ends.
* **What ends listening:** `live_stop`, `transport_stop`, `stream_stop` of that stream, another project, and a `compile` of a spec that plays something else, also when it fails. The last window is unloaded and the Score compiled before is forgotten; the connection stays open.
* **`compile` of a stream spec** checks it against the rows received, and never ends listening, which goes on with the spec it started with. Before any row the report is `ok` with no `score`. So a compile the user did not ask for, such as the one after a correction, cannot end it either: while a stream is heard the session's spec is the stream's, unless the user changed it.
* **While a stream is heard** `transport_set_speed`, `transport_set_loop` with a range and `export_render` are refused (`SNR-APP-102`). `cursor_set` moves the cursor and gives its text, with no point cue. Pause says "Paused" and no value.
* **The window** (`data.source.window`) counts rows when the spec has no time field: as many as play in it at the spec's pace. A spec without one gets 30 seconds of sound, and one `live_notice` with the warning `SNR-SPEC-049` when listening starts; `live_start` refuses one longer than a Score can last (`SNR-APP-073`; 04 §6.4). When the time field goes back by more than 5 seconds of sound, as after a sensor restarts, the rows since then follow the ones before on the timeline, and the last window from before stays until it has been heard (F-266, F-267).

#### Finding a cell

> Added 2026-12-27, approved by the coordinator under the owner's delegation, additive.

`table_find` finds the next or previous cell of a dataset that matches a query, in the order the table shows (keyboard §5.18). It replies `table_match`: the cell, if any, and how many cells match. It changes nothing and announces nothing; the UI moves the focus, and the focused row becomes the cursor as always.

* **Order:** rows in `table_page`'s order for the same `sort` (stable, missing values last), then the fields in table order. The search starts after `from` and goes on from the other end; `from` itself comes last, so a single match is found again with `wrapped: true`. Without `from`, or when the dataset no longer has its row, it starts at the first cell, and backward at the last.
* **Places:** `from` names a row by `__snr_row`, as `cursor_set` does, and a column as shown: 0 is the row number, 1 to n the fields, n + 1 the provenance. The reply names the row by its place in the order shown, which is a page's `offset`, and the column by its field.
* **Text, dates and timestamps** match when the text a page carries contains `text`, ignoring case (the two small letters of the Greek sigma count as one). `text` has at most 256 characters; a longer one is refused (`SNR-APP-105`). Blank text matches nothing.
* **Numbers:** `number` is plain decimal text: digits, with a minus sign or a fraction if it has them. It is text because a JavaScript number cannot hold every 64-bit integer, and it is compared after it is parsed as a decimal, so `28.70` is `28.7`, `5.0` is also the integer 5, and `-0` is 0. Anything else, such as `1e3` or `+5`, is refused (`SNR-APP-009`). The UI reads the number in the user's locale: it sends `5` for a typed `+5`, and no number for `1e3`, which is then only text.
  * Integers match when they are equal, all 64 bits of them.
  * Numbers that a page has as text (type `7`, B04-T09) match when they are equal in every digit: `1234.5` finds `1234.50`.
  * Floats match within half of the sixth decimal, the precision the table shows. So 0 also finds 0.0000001, which the table shows as 0. Infinities and NaN cannot be searched.
* **Booleans** match `truth`, and **missing values** match `missing`. A value that the table does not show (type `8`) is not missing, and is never found. The UI sets both by comparing the text with its own words, so the app core never sees localized text. A cell matches if any part of the query does.
* `__snr_prov` and `__snr_conf` are not searched.
* **Errors:** `SNR-APP-002` for a dataset that is not open, `SNR-DATA-050` for an unknown field, `SNR-DATA-051` for an order the data cannot have, and `SNR-APP-009`, `SNR-APP-105` and `SNR-APP-106` as said here.

**Outside the lock.** A search reads the whole table, since it also counts the matches. The host takes the table under its lock on the app core with `App::table_search`, which shares the data and copies none of it, and searches after releasing the lock, on a thread for blocking work, so no command waits for a search, `stop_all` least of all (A11Y-15). `App::dispatch` answers the same command with the same code, for hosts and tests that do not need this.

**One at a time.** The app core runs one search at a time, whoever asks. A newer one takes the place of an older one, which ends within the next 10,000 rows or matches with `SNR-APP-106`; so a search that was dropped in the UI does not make the next one wait for its end. The UI sends no second search while it waits for one, except from the dialog, which drops a search by F3.

#### Announcements from the UI

> Added 2026-12-28, B07-T01 part 1: approved by the coordinator under the owner's delegation; additive, so `PROTOCOL_VERSION` stays 1 (§5).

`announce { text, kind, ticket }` gives the app core a text that the UI composed. The app core puts it in the one queue with its own (keyboard §9), so that it is said in order and after the cue. It replies `announce { queued }` and later sends the text as an `announcement` event with the same `ticket`. `ticket` is a number that the UI counts up; the app core's own announcements have `null`.

| `kind` | For | In the queue | While data plays |
|---|---|---|---|
| `message` | A result: "Exported temps.flac" | Status | Said over the ducked sound |
| `afterSound` | A text that would disturb listening: the tutorial | Status | Waits until nothing sounds |
| `passing` | What the next key makes stale: a result count, the new speed | Navigation; only the newest is said; "repeat" does not repeat it | Said over the ducked sound; it never pauses |
| `refusal` | The answer to a key that cannot do anything | Response, as an error; the UI's announcer says only the newest | Said at once, politely; it never pauses |
| `failure` | Something failed or is missing | Status, as an error, polite | Said at once |
| `alert` | An error that interrupts | Status, as an error, assertive | Said at once |

**What the UI sends today: only `afterSound`, the tutorial's texts.** Every other text of the UI is said by the UI itself at once, as before, and the sound is not ducked under it. These texts move in a later step of its own, and only then does the table hold for them. That step needs:

1. **The measurement:** how much later a text reaches the live region this way in the real app, with nothing playing. More than 50 ms in 5 % of cases (INFER) speaks against it. Measured on 2026-12-28: 0 of 200 ([F-375](../research-paper/findings-log.md)).
2. **An answer for a text that was queued and never comes back,** for example because the control thread hangs. There is no time limit, so nobody would hear it. For the tutorial that is acceptable: its text stays in its tab and in the history. For results and errors it is not.
3. **A decision on ducking under `passing` texts:** typing in the palette while data plays would keep the sound 20 dB down until the typing ends.

Rules:

* **Who speaks.** The UI says a text only when its event arrives, through its announcer and by the `speech.announcer` route, live region and native alike. `selfVoiced` and `muted` mean what they mean for every announcement. When the request is refused, `queued` is false, or the host does not have the UI's subscription to `announcements` yet, the UI says the text itself and ignores a later event with that ticket. It sets no time limit: a late event would then say the text twice.
* **Errors.** With `speech.route: screenReader` the UI never sends `failure` and `alert`; it says them itself at once. They must not depend on the control thread, which also opens the audio device. With `selfVoicing` it will send every kind (B07-T11).
* **Speech off** is applied by the app core when the text is queued: `message`, `afterSound` and `passing` are muted, the others are not (OD-30).
* **`stop_all`** drops what waits, unsaid. A UI that has something to say about the stop sends it after the reply.
* **The history.** The UI writes its text when it hands it over, and does not write the event again. The history therefore also has texts that were replaced or dropped.
* **The lock.** A host does not take its lock on the app core for `announce`, or a long compile would hold every text back. It keeps the handle `App::ui_texts`, which only passes the text to the control thread; `App::dispatch` answers the same request in the same way. The UI sends one text at a time, after the reply to the one before, so they keep their order.
* **Limits.** A text of more than 2,000 characters is refused (`SNR-APP-107`), and the UI says it itself. A text can hold a file's name, never a path, and is not written to diagnostics logs.
* **An older host** refuses the command, and the UI speaks as before.

#### The tutorial

> Added 2026-12-28, B07-T01 part 2: approved by the coordinator under the owner's delegation; additive, so `PROTOCOL_VERSION` and `settingsVersion` stay 1 (§5). The project format does not change.

**Why.** The tutorial plays data that is ours. In the session it would look like the person's work: autosaved, offered after a crash, asked about when the window closes.

**Opening it.** `tutorial_open { data }` replies `project`, as `project_open` does. It replaces the session with a project that is built into the app: one dataset, `"year"` (12 made-up monthly temperatures), and its spec.

* It neither compiles nor plays. The UI compiles as after `project_open`, and the person starts the sound (HS-04).
* The values are `exact`: read from a data file that is built into the app. The dataset's name says that they are made up.
* It reads no file of the person's, writes none, and does not enter the recent list.
* The app core asks nothing, as with `project_new`. **The UI asks first**, with New project's question, on `unsavedWork`.
* This session's autosaves are deleted once the tutorial's project is open. If opening fails, the session and its autosaves are as before.

**Data for practice.**

> Added 2026-12-28, B07-T01 part 4: approved by the coordinator under the owner's delegation; additive, so `PROTOCOL_VERSION` stays 1 (§5). The settings and the project format do not change.

`data` is `"year"` or `{ "practice": { "seed": n } }`, with `n` a whole number from 0 to 4294967295.

* The app core makes 12 monthly temperatures from the seed: whole degrees between 0 and 30, one rise and one fall, and one warmest month. The warmest month is in the first, the middle or the last four months, each about as often.
* **The same seed gives the same temperatures** on every computer. They are made with whole numbers from a seeded generator, without the clock. The generator hashes the seed first, so seeds that differ by 1 give rounds that have nothing in common.
* **The seed is written down** in the `seed` field of the spec that opens with the data. So a round can be replayed from what the Spec tab shows, and a test can name its rounds.
* The pitch range stays 0 to 30 °C, so a pitch means the same temperature in every round. 0 and 30 are in the range, and nothing says that they are clamped or outside it.
* All else is as for `"year"`: not the person's work, no question, no autosave, nothing in the recent list, and nothing plays.

**Who chooses the seed.** The UI, once for each round. **The random first seed is drawn in the UI** (`seed` in `useTutorial.ts`), never in the app core and never in a compile or render path (ADR-0013). So the same person gets other rounds the next time. Each further round adds 1. A test gives the first seed. The UI works out the month it asks about from the same seed. The seed is not in the settings.

**Answers stay in the window.** They are not sent to the app core as answers and not stored. The feedback is said like every other text, so it is in the list of announcements until the app closes.

**Marked as not the person's work.** `ProjectSummary` gains `tutorial: boolean`: the session holds the tutorial's project as it was opened. While it is `true`, `unsaved` and `unsavedWork` are `false` and no autosave is written. `name` is "Untitled", and the UI shows "Tutorial". It becomes `false`, and `project_changed` says so, with the first of these:

| The person | What happens |
|---|---|
| opens a data file, a chart, a function or a live sound | The tutorial's data is closed first, so the new data starts in an empty project. If the new data cannot be read, the tutorial stays as it was |
| closes the tutorial's data | An empty project |
| starts, opens or recovers another project | It replaces the tutorial, as it replaces any project |
| edits the spec, by any command | The project is their work from then on: unsaved, autosaved, asked about. The tutorial's data stays in it. The app core says so once |
| saves it with Save as | It is an ordinary project in their file |

Playing, moving, finding, exporting, and changing the level or other settings change nothing.

**What happens when.**

* **Unsaved work is open:** the question comes, and Cancel leaves everything as it was. The person's project does not come back by itself afterwards; "End for now" says that a saved one is under Open recent.
* **Work from an earlier session** is untouched, and its offer comes first. After a crash in the tutorial there is nothing of the tutorial to recover.
* **The window is closed in the middle of a step:** there is no question. The step was stored when it began.
* **The next start** opens no data and says nothing by itself. The Project region offers to continue, and Continue begins the step from its start.

**Settings.** `settings.tutorial` is `{ state, step }`, which the UI writes with `settings_set`:

| `state` | Meaning | Offered in the Project region |
|---|---|---|
| `new` (default) | Never started | Start, or do not offer again |
| `running` | Started, and not ended by the person | At the next start: continue, or do not offer again |
| `ended` | "End for now" or "Do not offer again" | No. The Tutorial tab and the palette have it |
| `finished` | The last step is done | No. It starts at the first step again |

* `step` is the step's name (`level`, `startStop`, `highIsMore`, `readValue`, `move`, `ask`, `yourData`) or `null`. A name this version does not know is read as `null` and never makes the file unusable.
* **Nothing about how the person did is stored:** no answers, no times, no number of tries.
* An older version of the app cannot use a settings file with a field it does not know. It keeps a copy, as for every setting added so far.

**The quiet first start (HS-03).**

* The first start stores `audio.volumeDb: -20` at once, so later starts have the same level. It is the first start when there is no settings file and no recent list. A settings file that was deleted while its last good copy is there counts too. −20 is INFER.
* No stored level changes, and `Settings::default()` stays at 0 dB.
* `audio.firstLevel: boolean` (`false` when absent) says that the level is the app's own and the person has not been told. While it is `true`, the first playback that ends, or is paused or stopped, is followed by one text through `announce` with `afterSound`: that the volume starts low and how to change it. The UI then sets it to `false`. **A sound that does not end**, such as a live stream, is followed by it at the first pause or stop. Until a first sound is played, nothing is said.
* The app core sets it to `false` when the volume changes. In the tutorial's step about the level, that step's own text is said instead.
* **When settings are lost** (damaged without a good copy, from a newer version, or unreadable), the volume is −20 dB as well (F-374, INFER), and the notice says that it starts low.

#### Checks

> Added 2026-12-28, C05-T11, approved by the coordinator under the owner's delegation, additive.

**Why.** The lint, the suggester and the detectors had no place in the app: a finding stood among some forty notes about defaults, without a fix, and the suggestions were on the command line only. The commands give the app what `sonarithm lint`, `sonarithm suggest` and the next-insight key give, in the user's language. They only read. Every change is a `spec_apply` that a person asks for, so each is one undoable edit.

* `lint_list` replies `lint { findings, experimental, generation }`: the last compile's findings, whether it gave a Score or not, selected by the function `sonarithm lint` uses (`sonarithm::lint::findings`), notes about defaults with a lint rule included. It compiles nothing. Before any compile it fails with `SNR-APP-004`. `experimental` is the spec's `lint.experimental`. A finding is `{ diagnostic, fixable, rule, note }`; `rule` is the one of its rules that `lint.suppress` takes to turn it off, `null` where nothing can.
* `fixable` promises only that there is an edit to try. Four findings can have one, because the rule itself names the value: a static reference tone (`SNR-LINT-013`), pitches outside the expanded range (`012`), pan that repeats pitch (`005`) and tones too fast (`001`). ECHOMETRIC names the edit. A spec that plays a live stream has none, because its rows keep changing.
* `lint_fixes` replies `lint_fixes { fixes, generation }`. The app core applies each edit to a copy of the spec, fills in the profiles (ADR-0020 §3) and compiles that. There is a fix only if the finding is gone and no other has come; a note about a default does not count as another finding. A fix is `{ finding, edit }`, where `finding` is the place in the list of the same generation and `edit` is `{ label, patch }`. A fixable finding without an entry has no fix, and a view says so in words.
* **The lock.** The work takes a compile for each edit, so a host does not hold its lock for it, as for `table_find`: `App::lint_fixes` takes what it needs, and `LintFixes::run` works without the app. A newer call, a change of the spec and a compile end it between two stages, with `SNR-APP-109`. For the person that is no error: a view says nothing and asks again when it is quiet.
* **The generation** counts the changes of the spec and its compiles. `spec_apply { patch, label, generation? }` with an older one is refused with `SNR-APP-040`, also where the patch alone would still apply: the fix was tried on another spec, other data or another profile, and its name may no longer be true. Without `generation`, `spec_apply` is as before.
* `label` says what holds afterwards and what is lost: "pitch range back to the default (400 to 1,400 hertz)". A view puts "Fix: " before it on the button, and "Fixed: " when it is done. Where a profile fills the key, it says "your profile's" or "the project profile's", with that value.
* `note` says that the value behind the finding comes from a profile and names it. The spec then has nothing to remove, so there is no fix.
* `suggest_mappings` replies `suggestions { list, notes }`; a suggestion is `{ title, reasons, rules, experimental, options }`, and an option `{ label, patch }`. The suggestions are for the spec as written and for this listener: a direction that a profile decides is not asked about (SDR-15). The order says nothing about importance, and no option is the default.
* `insight_list` replies `insights { list }`; an insight is `{ kind, series, text, qualifier, dataset, row }`. The insights come from the navigation tree, series by series in the order of the next-insight verb. Those at no point come last, such as the note that a list was cut. `text` ends with `qualifier`, so a view that shows only the text still says that a value is an estimate. `dataset` and `row` are for `cursor_set`; `dataset` is `null` for a spec that holds its own data. While a live stream is heard the command is refused, as the explorer is.
* `nav_query { query, series? }`: `series` is the track of the series to ask about; without it nothing changes. A track that no series plays, or that a filter took out, gives `SNR-APP-108`, never an answer about another series; the message names the series and says that a filter took it out.
* The patches start with `test` operations, so one that comes too late is refused with `SNR-APP-040`. A page writes `400.0` as `400`, so `test` compares numbers by value. Whole numbers are compared exactly, also beyond 2^53. This is a change for every `spec_apply`, the Inspector's included.
* The rules' texts are no command: `cargo xtask codegen` writes them from [design-rules.md](../research/design-rules.md) to `packages/ipc/src/generated/rules.ts`, in English.

#### Meter frames

> Amended 2026-10-30, B01-T04, approved by the coordinator under delegation.

A meter frame is not an `Event`. The app core hands it to `EventSink::meters`, and the host sends it on the `meters` channel as 32 raw little-endian bytes, so a frame can never travel as JSON (09 §2).

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | Magic `SNRM` |
| 4 | 2 | Frame version, `1` |
| 6 | 2 | Flags: bit 0 the master limiter engaged in the window; bit 1 the last frame (the transport stopped, paused or lost its device). The other bits are `0`, and readers ignore them |
| 8 | 8 | Sequence number (u64) |
| 16 | 8 | Transport position in seconds (f64) |
| 24 | 4 | Peak, left (f32, linear; `1.0` is full scale) |
| 28 | 4 | Peak, right (f32) |

* **Rate.** While playing, at most one frame every 1/30 s. When playback stops, pauses or loses its device, one frame with bit 1 set and zero peaks follows, so a meter falls to silence instead of freezing at its last peak.
* **Peaks.** Each peak is the maximum over the render graph's last complete 50 ms window (`sonarithm_render::METER_WINDOW`). That window is longer than the gap between two reads, so no peak is missed. The window runs on the audio thread with fixed state and no allocation (checked under `allocation-counter`). It reaches the control thread through the engine state's triple buffer, with no lock.
* **Versioning.** A change of size, field order or meaning increments the frame version. A new flag bit does not, because readers ignore unknown bits. Adding this frame kind did not change `PROTOCOL_VERSION` (§5).
* **Readers are strict, as for views (§6).** A buffer of another length, magic or version is refused with `SNR-APP-050` and dropped, never guessed at.
* **Accessibility.** Meter frames are never announced through live regions: they would bury every other announcement. The UI may answer the user's own question about the level from the frames it already has, once per question (added 2026-12-27, approved by the coordinator under delegation). A meter shows limiter engagement as text or an accessible state, not by colour alone (DL-X08).

Layout: `crates/sonarithm-app/src/ipc/meters.rs`. TypeScript: the generated `METERS` constants and `readMeterFrame` in `@sonarithm/ipc`.

### 5. Versioning

`PROTOCOL_VERSION` is one integer, `1` for this ADR. The UI's first request is `hello { protocol }`. A different number fails with `SNR-APP-001` and a message naming both versions and the fix (build host and UI from the same commit). Host and UI ship together, so a mismatch only happens in development.

* Adding a command, an optional field, a reply variant or an event kind does not change the number.
* Removing or renaming a command or field, or changing a meaning or unit, increments it, with a CHANGELOG entry. Once tests, plugins or external consumers depend on the protocol, such a change needs an RFC (rfcs/README §1).

### 6. Binary views

Bulk responses (`view_get`, `table_page`, `playhead_map`; B04) are one little-endian buffer: a 32-byte header, a column directory and 8-byte-aligned column data, so the UI makes typed-array views without copying.

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | Magic `SNRV` |
| 4 | 2 | Header version, `3` (`2` before the types `7` and `8`, `1` before the kind `4`) |
| 6 | 2 | Kind: `1` M4 tile, `2` LTTB tile, `3` table page, `4` playhead map |
| 8 | 4 | Column count `c` |
| 12 | 4 | Reserved, `0` |
| 16 | 8 | Row count `n` |
| 24 | 8 | Data generation (changes when the dataset changes) |
| 32 | 16 × `c` | Column directory: data type (u16, below), flags (u16: bit 0 has a validity bitmap), name length in bytes (u32), data offset from the buffer start (u64) |

Column names follow the directory, then each column's validity bitmap (if any, `⌈n/8⌉` bytes) and data, each padded to 8 bytes.

| Data type code | Values |
|---|---|
| `1` f64 | 8 bytes per row |
| `2` i64 | 8 bytes per row |
| `3` UTF-8 | `n + 1` u32 offsets, padded to 8, then the bytes |
| `4` bool | 1 byte per row, `0` or `1` |
| `5` provenance class | 1 byte per row: the position in the 03 §4 list, `0` `exact`, `1` `vector`, `2` `cv_estimate`, `3` `ml_estimate`, `4` `cloud_estimate`, `5` `user_edited`, `6` `derived`, `7` `synthetic` (the same codes as the canonical `__snr_prov` dictionary) |
| `6` confidence | 4 bytes per row (f32 in `[0, 1]`); null (not applicable) through the validity bitmap |
| `7` number as text | The same layout as `3`; each value is a plain decimal number: an optional `-`, digits, and `.` with digits if it has a fraction (`-1234.50`). For numbers that no `1` or `2` holds exactly: unsigned 64-bit integers and decimals. Lengths of time come this way, too, in the column's own unit. A row without a value has `0` there |
| `8` not shown | 1 byte per row, the kind of the value, the same in the whole column: `0` list, `1` record, `2` raw data, `3` other. The row has a value that the app does not write; a row without a value is null through the validity bitmap |

**Missing and not shown (B04-T09, F-330).** Added 2026-12-28, additive, approved by the coordinator under the owner's delegation; `PROTOCOL_VERSION` stays 1, and the header version rises to 3 by the rule below. The validity bitmap says one thing only: whether the row has a value. A value that a page cannot write is never sent as null. It is a column of type `8`, and the table names what it is. A column's type follows the type of the data, never the content of the page.

**Provenance (AGENTS.md rule 7, 03 §4).** A table page of a table that has provenance columns carries them as a `5` column named `__snr_prov` and a `6` column named `__snr_conf`, so the UI can qualify estimates. A table without them is all `exact`, and its pages omit both columns (03 §4 rule 1). Tiles carry no provenance: they are for drawing; the UI reads a point's provenance from its table row.

**The playhead's path (`playhead_map`, B04-T04).** Added 2026-12-26, additive, approved by the coordinator; `PROTOCOL_VERSION` stays 1, and the header version rises to 2 by the rule below.

* **Why.** A clock anchor gives Score time, and a plot's x axis is a field. Rows are placed by their rank, not by their x (07 NUMISONA), so by default the two are not proportional, and only the compile knows which row plays when. A UI that guessed would point at other data than the one heard.
* `playhead_map { dataset, x, y, range, pxWidth }` replies a view of kind `4` with the columns `t` (f64, Score seconds, ascending) and `x` (f64, in the units `view_get` gives). Between two rows the line moves evenly; before the first it is at the first, and after the last it stays there.
* **Which series.** The one that plays the field `y`, else the first that is heard. A series that the explorer's filters took out is not heard.
* **No rows** when there is no true answer: nothing is compiled, the Score plays other data, every series is filtered out, `x` holds categories, or a live stream has been heard since the last compile. The plot then shows no playhead. A dataset that is not open is `SNR-APP-002`.
* **Thinned.** Of consecutive points in one pixel column of `range` only the first and the last are sent, so the line is at most a pixel off. `range` is the shown x range, as for `view_get`; `null` is all of x.
* **When to ask.** After each compile, and when the shown fields, range or width change. The playback speed changes nothing: times are Score time.

**Readers are strict.** A reader rejects a buffer with another magic, an unknown header version, an unknown view kind or an unknown data-type code, or one that ends early, with `SNR-APP-050` ("not a binary view this version reads"); it never guesses. Adding a data-type code or a view kind, or changing the layout, increments the header version; host and UI ship together, so a mismatch is a development error, as for `PROTOCOL_VERSION`.

B01-T02 generates the header constants for TypeScript from the Rust constants; B04-T03 implements the kinds.

### 7. Privacy (AGENTS.md rule 9, ADR-0012)

* `IpcError` messages and hints, diagnostics, replies and events never contain an absolute user path or personal data. A file is named by its file name alone, as the data layer's redacted locator does (03 §2, `locator_redacted`); an export result names the files it wrote, not their folder.
* Paths a user passes in (a dataset to open, an export target, later a project) are canonicalised and validated in the app core, not in the host: the file must exist and be a regular file of a supported type, or, for a target, its folder must exist; nothing outside what the user chose is read or written.
* The protocol has no command that sends data off the machine; network features (B06 streams) need their own per-action consent (ADR-0012).
* `stream_offer` reads only the text it is given: nothing on disk or the network is touched before the user confirms. A file to follow is resolved in `stream_connect`, because resolving a network path (`\\host\share\…`) opens a session with that host. The offer's `host` names that host, read from the path's text, so the consent prompt says which computer will be contacted. (Amended 2026-12-06, B06-T06 review; `StreamOfferInfo.host` and `stream_set` approved by the coordinator under the owner's delegation, additive.)
* A spec's instruments (SoundFonts, C04-T04) are read when it compiles. A relative path is read from the saved project's folder, never from the app's working directory. In an unsaved session nothing is read: the tracks play the mallet, and the compile report says so once, naming the tracks, not the path (`SNR-APP-099`). An absolute path the user wrote is read as written (it warns, `SNR-SPEC-052`). Export reads from the same folder, so it plays the same files; in an unsaved session it fails and asks the user to save the project first, so no file is written with another instrument. Messages name the file alone. `file` data sources are unchanged (OD-34).

### 8. Layering

`sonarithm-app` may depend on the facade `sonarithm`, as the plan's B01-T01 row says ("sessions over the facade"), so the app reuses its compile and render paths instead of copying them. [02 §3](../architecture/02-repository-and-crate-layout.md#3-dependency-rules-enforced) and `cargo xtask check-deps` gain the edge `sonarithm-app → sonarithm`. A rule that `sonarithm-desktop` depends on nothing below `sonarithm-app` except `sonarithm-core` types comes with B01-T03.

### Consequences

* Good: the scenarios of testing-strategy §10 drive the exact protocol a host exposes, headless and on three OSes; an Electron host only forwards JSON.
* Good: estimates stay qualified in every view, and nothing in the protocol leaks a user's folders.
* Good: one enum per direction gives one generated TypeScript union per direction (ADR-0011), so the UI cannot send an unknown command.
* Bad: Tauri's per-command permissions cannot tell commands apart if a host uses one generic handler. All commands are the app's own and the webview loads no remote content (09 §4), so the risk is small; B01-T03 decides the handler shape.
* Bad: the typed client still maps each command to its reply variant by hand (ADR-0011's known gap); a contract test per command covers it.

### Confirmation

B01-T01: integration scenarios drive `App::dispatch` with JSON requests and the null audio backend, and check that no reply, error or event carries the test's absolute folder. B01-T02: the generated TypeScript types, the version-mismatch test, the header constants and the strict reader. B04-T03: payload tests of each binary kind, provenance columns in table pages included.

Accepted on 2026-10-21 by the coordinator under the owner's delegation of ADR approvals, with the provenance encodings (§6) and the privacy rules (§7) added at review.

## Pros and cons of the options

### A. One request enum in the app core

* Good: protocol and dispatch are tested without any host; names cannot drift between hosts.
* Neutral: the host still needs one Tauri command (or one per request) and a channel per `Event` channel.

### B. One Tauri command per request

* Good: matches Tauri's examples; per-command permissions.
* Bad: the command list lives in the host, so an Electron host would repeat it; dispatch logic tends to leak into the host, against OD-15.

### C. tauri-specta

* Good: generated command signatures.
* Bad: still a release candidate ([ADR-0011](0011-typed-ipc-ts-rs.md)); ties the protocol to Tauri.

## More information

* Builds on [ADR-0011](0011-typed-ipc-ts-rs.md) and OD-15 ([open-decisions](../planning/open-decisions.md#closed-decisions)); evidence from A02 spike 3 (F-040, F-041, F-042).
* Revisit if the protocol gains external consumers (plugins, a remote UI), which would need an RFC for the versioning policy.
