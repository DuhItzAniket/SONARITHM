# 09 · Desktop Application: Tauri Host, IPC and Frontend

> **Status:** Baseline v1 (2026-10-18). Built in Stage B (B01–B05). The shell choice is provisional until the A02 gate.
> **Decisions:** [ADR-0002 Tauri](../decisions/0002-desktop-shell-tauri.md), [ADR-0003 React + React Aria](../decisions/0003-frontend-react-and-react-aria.md), [ADR-0011 typed IPC](../decisions/0011-typed-ipc-ts-rs.md).
> **Design:** [design-language.md](../design/design-language.md), [keyboard-and-navigation.md](../design/keyboard-and-navigation.md).

## 1. Process and module structure

The desktop app is **one process**. The Rust core runs in-process with the Tauri host. The UI is a React application in the system webview (WebView2, WKWebView or WebKitGTK).

```text
apps/desktop/
├── src-tauri/                     # crate sonarithm-desktop
│   ├── src/main.rs                # builder, plugins, window, menus
│   ├── src/commands/              # #[tauri::command] handlers, thin: validate → call sonarithm-app
│   │   ├── dataset.rs  compile.rs  transport.rs  nav.rs  inspector.rs  export.rs  project.rs  settings.rs
│   ├── src/channels.rs            # clock anchors, meters, diagnostics, announcements
│   ├── src/a11y/                  # optional native announcement plugin (OD-05)
│   ├── capabilities/*.json        # Tauri permission sets (least privilege)
│   └── tauri.conf.json            # CSP, bundle, updater
└── src/                           # React UI
    ├── app/        # frame, regions, routing-free workspace layout, command palette
    ├── features/   # data-tree, plot, table, spec-editor, inspector, transport, diagnostics, announcements, tutorial
    ├── state/      # Zustand stores; XState machines (transport, export, validation)
    ├── ipc/        # re-exports @sonarithm/ipc (generated types + typed client)
    └── main.tsx
```

Shared packages: `@sonarithm/ui` (tokens and React Aria components), `@sonarithm/viz` (uPlot, WebGL2 layers, playhead), `@sonarithm/ipc` (generated TypeScript types and client). See [02-repository-and-crate-layout.md](02-repository-and-crate-layout.md).

## 2. IPC design

Tauri offers three primitives with very different performance ([notes/05 §1](../research/notes/05-desktop-frontend-stack.md)): **commands** (request/response), **channels** (fast, ordered streams) and **events** (JSON, not designed for throughput).

| Traffic | Primitive | Encoding | Rate |
|---|---|---|---|
| Requests (open, compile, set channel, export, nav move) | Command | JSON (serde ↔ generated TS types) | On demand |
| Bulk data (downsampled views, table pages, spectrogram tiles) | Command returning `tauri::ipc::Response` | **Binary** (little-endian typed arrays plus a small header) | On demand |
| Transport clock anchors | Channel | Compact JSON or binary | On change, plus every 2 s |
| Meters | Channel | Binary frames, batched | 30 Hz |
| Diagnostics, announcements, job progress | Channel | JSON | On change, rate-limited |
| App-wide notifications (device changed, update available) | Event | JSON | Rare |

**Rules.** No JSON events on hot paths. No per-frame IPC: the playhead is extrapolated in the UI ([06 §9](06-audio-engine.md#9-latency-and-clock-synchronization)). Every payload type is generated from Rust (ts-rs), so the frontend never hand-writes protocol types.

**Handler shape (B01-T03, as ADR-0017 left to it).** The host has four generic commands, not one per request: `ipc_dispatch` (a JSON `Request` to `App::dispatch`, but `table_find` to `App::table_search`, which runs outside the lock and on a thread for blocking work), `ipc_binary` (to `App::dispatch_binary`, replying with a raw `ipc::Response`), `ipc_subscribe` (a Tauri channel for one ADR-0017 channel; returns an ID) and `ipc_unsubscribe`. A request that is not a protocol message fails with the app core's `SNR-APP-009`. Commands run on Tauri's worker pool, never on the window's thread. The UI side is `createTauriTransport` in `apps/desktop/src/ipc/`; it rejects a binary reply that arrives as JSON (F-042). Tauri's per-command permissions therefore cannot tell requests apart (ADR-0017, consequences); the capability allows only these commands and no plugin. Commands outside the protocol, which only the host can carry out, have a permission each: `announce_native { text, assertive, passing }` (B03-T04; `passing` marks a text that a later one may replace, [ADR-0025](../decisions/0025-unsafe-register-desktop-host.md)) and `close_window` (B05-T09).

**As built (B01-T04): hot paths.**

- **Clock anchors** are JSON on `clock`: one on every change (play, pause, stop, seek, speed, loop, device change, end of playback) and one every 2 s while playing, which a change restarts. A `Pacer` in `sonarithm-app/src/transport.rs` times both anchors and meters, and the unit tests drive it with synthetic instants.
- **Meters** are binary and never JSON. The render graph keeps the master's peak over 50 ms windows (`sonarithm_render::METER_WINDOW`) and publishes the last complete one in `GraphStats::meter`, with no allocation. A window lasts longer than the gap between two reads, so a 30 Hz reader misses no peak. While playing, the control thread sends one `MeterFrame` at most every 1/30 s through `EventSink::meters`, which is not part of the `Event` enum. When playback stops, pauses or loses its device, it sends one last frame with zero peaks and the last flag set, so meters never freeze at a peak. The host sends its 32 bytes raw on the `meters` channel. Tauri hands frames under 1 KiB to the page as an `ArrayBuffer`, and `IpcTransport.meters` reads them with `readMeterFrame`. That reader is strict: another magic or version is dropped with `SNR-APP-050`, never guessed at. Meters are never announced through live regions (a test checks that no UI code reading meters reaches the announcer); only the user's own question about the level is answered, once per question. A meter shows limiter engagement as text or an accessible state, not by colour alone. The layout is the ADR-0017 §4 amendment ("Meter frames", approved 2026-10-30); it is in `crates/sonarithm-app/src/ipc/meters.rs`, and its constants are generated as `METERS`:
  - magic `SNRM`;
  - a u16 version;
  - u16 flags (bit 0: the limiter engaged; bit 1: the last frame; other bits zero, and readers ignore them);
  - a u64 sequence number;
  - the f64 position in seconds;
  - two f32 linear peaks.
- **The rest.** Job progress stays at 10 per second per job (B01-T01), and announcements are paced by the sequencer (08 §4). The host sends no Tauri events at all: a test checks its source.
- **PB-09.** The desktop smoke run times 30 `view_get` calls of a cached 1.2 MB M4 view, from request to `ArrayBuffer`, on the three CI operating systems, and reports p50, p95 and max. CI runs a debug build on shared runners, so it reports the number but does not gate on it. The [benchmarks log](../research-paper/benchmarks-log.md) records release-build runs on HW-01.

### 2.1 Command surface (initial)

| Command | Returns | Phase |
|---|---|---|
| `dataset_open(path) / dataset_close(id)` | `DatasetSummary` (fields, inferred types, L1/L2 summary, nav root) | B01 |
| `view_get(dataset, x_range, px_width)` | Binary M4 tile | B04 |
| `table_page(dataset, offset, limit, sort)` | Binary columnar page + header | B04 |
| `table_find(dataset, query, field, sort, from, backward)` | `table_match`: the cell and how many match ([ADR-0017 "Finding a cell"](../decisions/0017-ipc-protocol-v1.md#finding-a-cell)). Run outside the lock on the app core | B04 |
| `announce(text, kind, ticket)` | `queued`: the UI's text goes through the app core's queue and comes back as an event when it may be said ([ADR-0017 "Announcements from the UI"](../decisions/0017-ipc-protocol-v1.md#announcements-from-the-ui)). Run without the host's lock | B07 |
| `tutorial_open(data)` | `ProjectSummary` with `tutorial` set: the tutorial's own project, which is never taken for the person's work ([ADR-0017 "The tutorial"](../decisions/0017-ipc-protocol-v1.md#the-tutorial)) | B07 |
| `spec_get / spec_apply(patch) / spec_validate(text)` | Spec, diagnostics | B05 |
| `compile(spec_id)` | `CompileReport` (diagnostics, duration, track summary) | B01 |
| `transport_play / pause / stop / seek / set_speed / set_loop` | `TransportState` (authoritative) | B01 |
| `nav_move(verb) / nav_where / nav_query(kind)` | `nav_move`: `NavResult` (the cursor, the outcome, its earcon, the highlight span, whether it was announced; the cue ID follows with the point cue). `nav_where` and `nav_query`: `announce`. They read and move the one cursor of `cursor_set`, never a second one ([ADR-0017 "Navigation"](../decisions/0017-ipc-protocol-v1.md#navigation)). | B03 |
| `modality_toggle(modality) / choices_reset` | `effective`. The explorer's toggles write the saved explicit-choice layer over the profile; never all of speech, sonification and braille off (`SNR-APP-094`) ([ADR-0017 "Modality toggles"](../decisions/0017-ipc-protocol-v1.md#modality-toggles)) | B03 |
| `cursor_set(dataset, row, origin) / cursor_get` | `CursorState`, and a `cursor` event to every view (B04-T06) | B04 |
| `inspector_set(track, channel, value)` | `SpecPatchResult` (undo token). As built: the inspector sends `spec_apply` patches (B05-T01, B05-T02) | B05 |
| `spec_effective` | The spec as the compiler reads it, defaults and their rules, and the concept table ([ADR-0017 "Spec effective values"](../decisions/0017-ipc-protocol-v1.md#spec-effective-values)) | B05 |
| `lint_list / lint_fixes / suggest_mappings / insight_list` | The last compile's lint findings, the edits that settle them, the mapping suggestions and the insights in words. They only read; a fix or a suggestion is applied with `spec_apply`. `lint_fixes` compiles, so it runs outside the lock on the app core ([ADR-0017 "Checks"](../decisions/0017-ipc-protocol-v1.md#checks)) | C05 |
| `history_undo / history_redo` | `SpecPatchResult` | B05 |
| `export_render(options)` | Job id; progress over a channel; `ExportResult` | B05 |
| `project_open / save / save_as / recent` | `ProjectSummary` | B05 |
| `settings_get / set`, `profile_get / set / import / export` | Settings and profile | B02, B03 |
| `settings_notices` | The notices about the settings held since the start: a damaged, newer or unreadable file, or refused keys ([ADR-0017 "Settings notices"](../decisions/0017-ipc-protocol-v1.md#settings-notices)) | B01 |
| `stream_connect / disconnect / pause` | Stream status | B06 |
| `devices_list / device_select` | `DeviceInfo[]` | B01 |
| `function_check / function_open / audify_calculate` | Canonical form and diagnostics; the function as a dataset with its critical points; the SDR-31 calculator ([ADR-0017 "Functions"](../decisions/0017-ipc-protocol-v1.md#functions)) | C03 |

**As built (B01-T01).** The protocol lives in `sonarithm-app::ipc` ([ADR-0017](../decisions/0017-ipc-protocol-v1.md)): one `Request` enum (`{"command": "<name>", "args": {...}}`), one `Reply` enum and one `Event` enum, and `App::dispatch` as the only entry point (`table_find` has a second one since 2026-12-27, ADR-0017 "Finding a cell"). Besides the commands above, B01 has `hello` (the version handshake), `dataset_list`, `spec_get`, `spec_set` (undoable), `transport_state`, `stop_all`, `job_status`, `job_cancel` and `job_list`; `history_undo` and `history_redo` already step through `spec_set` edits. `compile` compiles the session's spec against the open datasets, which specs name as `{"kind": "dataset", "id": "d1"}`. Spec and data problems come back as diagnostics in a `CompileReport`; `IpcError` (`SNR-APP` codes) is for commands that could not run. The transport runs on a control thread inside the app core that owns A05's `Player` (F-140), so the device opens on the first play and clock anchors, job progress, device changes and the end of playback reach the host's `EventSink` without polling. Replies, errors and events name files by their file name only, and the app core canonicalises and checks every path the UI passes (a regular data file to open, an existing folder to export into), so no user folder crosses the protocol (ADR-0017 §7).

**As built (B06-T07): live playback.** The Streams tab and the command palette start it with "Listen live" (2026-12-26; keyboard §5.16). `live_start(stream)` plays an open stream through the session's spec, whose source must be a stream with a pace of `secondsPerUnit` or `pointsPerSecond` (`SNR-APP-073` otherwise). A worker thread in the app core takes a snapshot of the stream about once a second, narrows it to the spec's `window`, compiles it with `Sonarithm::compile_stream` and moves the Score onto the stream's own timeline (`Score::offset`: the first window starts at 0, and a row keeps its Score time from one window to the next). The transport's control thread swaps each Score in while playing (`Player::swap`), keeps the playhead between 4 s and 0.5 s behind the newest data without leaving a row out or playing one twice, by playing faster or slower for a while (F-313, ADR-0017 "Listen live"; proposals, TODO(verify) with HP-11), and does not stop at a window's end. Nothing sounds until `transport_play`, or until the first window when `live_start` has `play` (A11Y-15). A window that does not compile sends one `live_notice` event (`SNR-APP-074`) per distinct problem and playback goes on with the last window that did. What ends listening, and what the session refuses meanwhile, is in [ADR-0017](../decisions/0017-ipc-protocol-v1.md) "Listen live". `TransportState` gained `live` and `xruns` (underruns since the session started). The stream keeps 100,000 rows whatever the spec says, so memory stays bounded at any rate (PB-11).

**As built ("Listen live"): the setup of listening.** `sonarithm-app/src/listen.rs` reads a stream's rows and when they came, suggests what to hear, and writes the spec (`stream_fields`, `spec_live`; ADR-0017 "Listen live"). The dialog holds no rule of its own. The transport's control thread notes each change of a stream's row count (`Arrivals`), which gives the rate, whether a field rises with the clock, and whether the stream is quiet. Not solved: rows have no arrival time of their own, so a stream without a time field whose rate varies drifts and then jumps.

**As built (C04-T09b): sending to other programs.** `sonarithm-app/src/outputs.rs` keeps the open outputs, at most one for MIDI and one for OSC, on the transport's control thread, which hands them its place every 10 ms. `OutputOpener` is the one way to a port or a socket; tests put a stand-in there. The app core keeps the data that a person agreed to send over the network and compares each new Score's with it (`same_data`, as for F-327). In the UI, `useOutputs` follows the open ones, `SendDialog` chooses and asks, and `OutputStatus` is in the first line of the Status region ([ADR-0017 "Live output"](../decisions/0017-ipc-protocol-v1.md#live-output), keyboard §5.20).

**As built (B06-T06): stream UI.** "Connect to a live stream…" (`stream.connect`, unbound, palette) opens a two-step dialog: the source (WebSocket, OSC over UDP, serial, MQTT, a file that grows) and its address, then the consent prompt, an alert dialog with the focus on Cancel. The prompt's text describes it, so a screen reader reads it before the button (F-306). It shows `stream_offer`'s description of what will open, and only its Connect sends `stream_connect` with the offer's one-time token (ADR-0012). The status region's Streams tab shows each open stream as a named group: its status in words, Pause and Hide notices as toggle buttons with a pressed state, and Stop (A11Y-16). Rust owns the streams (§3): the list is read again from each control's reply, on every stream-class announcement, and every 2 s while one is open, for the message counts. There is no stream status event yet.

- **Consent:** the consent step's default focus is Cancel, so Enter or Space on the prompt opens nothing. The app core opens streams through an injectable `StreamConnector` (`AppConfig::with_stream_connector`, `sonarithm_stream::connect` by default). In `tests/streams.rs` a recording fake proves that `stream_offer` never calls it and that `stream_connect` calls it exactly once per token, so no test opens a socket and `cargo xtask network-deny` runs every binary. `stream_offer` reads only the text it is given; a file to follow is resolved by the connector's resolver in `stream_connect`, after consent, because resolving `\\host\share\…` contacts that host. A recording resolver proves the offer never calls it. For such a path the offer's `host` names the computer, and the prompt says it will be contacted over the network. A second press of Connect while the first is answered is ignored.
- **Seeks:** Back and Forward send `transport_seek_by`, so the app core moves from its true position; it clamps every seek to the Score and, while live, to `TransportState.liveBand` (ADR-0017). The UI says the position of the reply, and adds up relative seeks queued behind a request in flight. Go to time shows the range rounded inwards and accepts the locale's decimal separator.
- **Stream controls:** Pause and Hide notices send `stream_set` with both flags, so one never lifts the other. After Stop the focus goes to the next stream's Pause, else the previous one's, else the empty-state text (`tabIndex` −1). A failed control is announced assertively.
- **What is shown and kept:** the dialog and the Streams tab show only what the user typed, or a file's name alone (ADR-0017 §7). Connecting changes neither the spec nor the project, so nothing about the stream is saved.
- **Scrubbing:** without a drag, the transport toolbar's Back and Forward 5 seconds and Go to time… send `transport_seek` inside the Score, or inside the live band. Each seek is said once (keyboard §5.10).

### 2.2 Versioning

The IPC protocol has a version constant shared by host and UI. Because both ship together, mismatches only happen in development. They fail fast with a clear error.

### 2.3 Electron fallback seam

The UI calls an `IpcTransport` interface (`invoke`, `subscribe`, `binary`). The Tauri implementation is the default. If the A02 gate triggers the fallback ([ADR-0002](../decisions/0002-desktop-shell-tauri.md)), an Electron implementation (Node bindings to `sonarithm-app` via napi-rs) replaces it, and the React code does not change.

**As built (B01-T02).** `@sonarithm/ipc` exports the generated protocol (`packages/ipc/src/generated/protocol.ts`: `Request`, `Reply`, `Event`, every payload type, `PROTOCOL_VERSION`, `REPLY_KINDS`, `EVENT_CHANNELS` and the `BINARY` layout), the `IpcTransport` interface, `connect(transport)`, which sends `hello` first and rejects with `ProtocolMismatchError` on a version mismatch, `createMockTransport` for tests and Storybook, and `readView`, which reads a binary view into typed arrays without copying and refuses, with `SNR-APP-050`, any header version, kind or data type it does not know. Provenance travels as its own data types (class codes named by the generated `PROVENANCE_CLASSES`, and confidences), so the UI can qualify estimates (ADR-0017 §6). `client.call(request)` resolves with the reply type of its command (`ReplyFor<C>`, generated from the Rust command table), so the hand-written part of the client is small.

## 3. Frontend architecture

| Concern | Approach |
|---|---|
| Framework | React 19.2, TypeScript strict, Vite, React Compiler |
| Components | `@sonarithm/ui` on **React Aria Components**: Tree, Table, GridList, Slider, Toolbar, Menu, Dialog, Tabs, ComboBox. No hand-rolled ARIA where RAC has a pattern |
| Layout | Fixed regions (menu/command bar + transport, data tree, centre tabs Plot \| Table \| Spec, inspector, status/diagnostics/announcement log) with resizable splitters. **No free-floating docking** as the primary layout; F6 cycles regions ([design-language](../design/design-language.md)) |
| UI state | Zustand stores (workspace, selection, panels, preferences) with transient subscriptions for hot values |
| Machines | XState v5: `transport` (mirrors the Rust authority), `export` (job lifecycle), `specValidation` |
| Authoritative state | **Rust owns** session, spec, transport and nav cursor. The UI renders projections and sends intents. This avoids split-brain state between UI and audio |
| Hot paths | Playhead and meters are drawn from `requestAnimationFrame` using refs and canvas or CSS transforms, **bypassing React reconciliation** |
| Plots | uPlot for line and time series (canvas); a custom WebGL2 layer for dense, waveform and spectrogram views; WebGPU is optional. All downsampling happens in Rust |
| Spec editor | CodeMirror 6 with the generated JSON Schema, diagnostics from Rust validation, and keyboard-accessible completion |
| Styling | CSS Modules + cascade layers + CSS custom-property tokens generated in OKLCH (`@sonarithm/ui/tokens.css`); the host sets `data-theme` on the root element from the `theme` setting, and `system` follows the OS ([design-language §5.4](../design/design-language.md#54-theme-selection-forced-colors-and-prefers-contrast)); `forced-colors`, `prefers-contrast` and `prefers-reduced-motion` honoured |
| i18n | Fluent message IDs shared with Rust announcement templates |
| Command palette | React Aria ComboBox + Menu (announced results), listing every action with its shortcut |
| Application frame | `apps/desktop/src/app/frame` (B02-T06): five landmark regions in the F6 order of design-language §4.1, keyboard splitters (`@sonarithm/ui` `Splitter`, APG window splitter), collapsed regions as an "Expand" control in the F6 cycle, and the Medium and Narrow layouts of §4.3 |
| Menu bar | **Native menus on every OS** (decided in B02-T06): the system menu bar on macOS, and the window's native menu bar on Windows and Linux, built with Tauri's menu API. React Aria Components has no menubar pattern, and native menus are what NVDA, Narrator, JAWS, VoiceOver and Orca already read. The menu lists commands from the command registry (B02-T07). Menu events reach the UI as commands, so the host keeps no command logic; if this needs a host command or an event channel beyond ADR-0017, B02-T07 proposes it to the coordinator first. Until then the app has no menu bar, and every command stays reachable from the palette (DL-P06) |

**As built (B01-T05): the transport machine.**

- `apps/desktop/src/transport/machine.ts` is the XState v5 `transport` machine, with two parallel regions.
  - The `status` region has `unknown`, `stopped`, `playing` and `paused`. It moves only when the app core reports a `TransportState`, in a command's reply or in a `clock` anchor, never on an intent.
  - The `request` region sends intents one at a time. A newer intent replaces one still waiting, and a failure keeps the last reported state.
- So the Rust state wins over any intent it did not carry out, and the machine never sends a command on its own (A11Y-15).
- `useTransport` runs one machine per connection: it asks for `transport_state` once, then follows the `clock` channel.
- The top bar's `TransportBar` has Play/Pause, Stop and Loop: one Tab stop with arrows inside. The buttons are disabled until a Score is loaded. Stop stays enabled while one is loaded, so pressing it never drops the focus.
- Play/Pause, Stop and Loop are commands (`transport.playPause`, `transport.stop` with Escape in the explorer, and `transport.loop`, unbound), so the palette reaches them.
- **The playhead in the plot.** The app keeps one `PlayheadClock` from the start, so a plot opened while playback is paused knows where it stopped. `DatasetPlot` asks `playhead_map` again after each compile, and when the data, the range, the width or what is heard change; a new Score is never shown with the last one's times. The line is moved in `@sonarithm/viz` outside React, is not announced, and is hidden with the visual modality (V).
- Seek and speed are intents of the machine. Speed has a menu in the toolbar and the commands of keyboard §5.3; the machine reports each answer (`sped`), so a refusal is said too.

**As built (B04-T02): the dense layer.**

- `@sonarithm/viz`'s `DenseLayer` draws three kinds of scene: waveforms (one min/max span per pixel column, from the app core's M4 tiles), spectrograms (dB bytes through a colormap texture) and lines of a million points or more.
- **WebGL2 first, Canvas2D otherwise.** WebGL2 is probed once on a throwaway canvas: a context opens and the shaders compile. A canvas that took a WebGL2 context cannot give a 2D one, so the real canvas asks for the context that works. The Canvas2D fallback reduces dense lines to M4 per pixel column, and `forceCanvas` takes it anyway.
- **Drawn once.** Positions are normalized to [0, 1] on upload, so 32-bit floats keep full precision. The data is drawn when the scene, size or theme changes, never per frame. What moves, such as the playhead (B04-T04), goes in the layer's overlay.
- **Accessible as one image.** Like `Plot`, the layer is named by the summary's L1, described by its L2, and not focusable.
- **PB-08.** The `perf` Vitest project records the script time of up to 60 zoom redraws of a million-point line, measuring for at most 8 s so a slow runner still writes the trace (it notes `cutShort`). CI's frontend-browser job reports it without gating (SwiftShader on a shared runner). B04-T08 runs the same trace in the app's own webview through the desktop smoke run (`pb08` in `smoke.json`) on all three CI hosts; the HW-01 WebView2 run is the owner's (#129).
- **Discrete GPU (F-044).** The `gpu` setting (12 §3) chooses the high-performance GPU on Windows; see the start-up arguments in §7.

**As built (B04-T05): the data table.**

- **Windows, not one collection.** React Aria's Table builds a node for every row and takes `aria-rowcount` and `aria-rowindex` from that collection, with no way to override them. A million rows cannot be one collection, and patching those attributes by hand would be hand-rolled ARIA (AGENTS rule 6). The Table tab therefore holds one window of 1,000 rows from `table_page` (`WINDOW_ROWS`, under the command's 10,000 limit), virtualized inside the window (approved by the coordinator, 2026-10-31; F-177).
- **The true position is content.** The first column is a row header holding the row's number in the whole table, in the table's current order ("500,001"), formatted for the locale. A screen reader names every cell by it. `aria-rowcount` describes the window. A visible line above the grid says which rows are loaded: "Rows 10,001 to 11,000 of 1,000,000".
- **Moving between windows.** ArrowDown or PageDown on a window's last row loads the next window and focuses its first row. ArrowUp or PageUp on the first row loads the previous window and focuses its last row. Primary+Home and Primary+End go to the first and last cell of the whole table. "Go to row…" (command palette, `table.goToRow`) loads the window that holds a row and focuses it. Every move keeps the focus in the same column, and the range is announced politely only when the window changes. A slower reply never replaces a newer window, and a jump pressed while another is loading replaces it. Any other navigation key pressed meanwhile starts from the cell the jump goes to, so the focus lands once. A move never takes the focus back from a person who has left the table meanwhile, and then says no range (F-247). Rows that cannot be read leave the table as it is, which is said as an error; with no rows at all, a Try again button stands in for the table (keyboard §5.6).
- **Sorting.** Enter on a field's header sorts through `table_page`'s `sort` and starts again at row 1. React Aria sets `aria-sort`, and "Sorted by temperature (°C), ascending" is announced.
- **Provenance (AGENTS rule 7).** A page with `__snr_prov` and `__snr_conf` gets a Provenance column. Estimates use speech's own messages (`announce-provenance`, `announce-provenance-confidence`, two decimals), so the table and speech say the same thing. Values stated plainly read "exact", "calibrated" or "edited". A missing value reads "no value", never a blank cell.
- **Not yet.** The Plot and Table tabs show the dataset opened last or chosen with Show in the Project region (F-300). Space to play from the focused row, and the focused row as the shared cursor, are B04-T06.

**As built (2026-12-27): finding a cell.** Primary+F searches the whole table through `table_find` (ADR-0017 "Finding a cell"; keyboard §5.18): the UI holds one window of rows, so only the app core can. The reply names the row's place in the order shown, and the move to it is the one of "Go to row…", with the match said instead of the range. The columns out of view are not rendered either, so a move scrolls sideways before it looks for its cell.

**As built (B04-T06): the linked cursor.**

- **One cursor.** Rust owns it (ADR-0017 "Cursor"). The table, the plot, the readout and the breadcrumb show the same `cursor` event in the same render, so they never disagree.
- **Table.** Its focused row is the cursor (origin `table`, not announced; OD-30), and the cursor's row is shown selected. A cursor moved elsewhere loads its window and scrolls its row into view only while the focus is outside the table; it never moves the focus.
- **Plot tab.** It draws the dataset's first time or numeric field as x and the next numeric field as y, from an M4 tile (`view_get`) as wide as the plot in device pixels. The cursor is a dashed crosshair with a square ring at the point, in the selection accent (`Highlight` under forced colours), moved without redrawing the plot. If the tile does not hold the cursor's row, its two values come from a one-row `table_page`.
- **Click to move.** A click on the plot moves the cursor to the nearest drawn point (origin `plot`), which Rust announces. The plot stays one image (A11Y-01): the click is a pointer convenience, and the table and the chart explorer (B03-T09) are the keyboard ways. B04-T07 adds the other non-drag alternatives.
- **Readout.** The Status region shows "Data row N" and the breadcrumb. It is not a live region.

**As built (B04-T07): zoom and pan without dragging (A11Y-26).**

- **Drag zoom.** A drag across the plot selects an x range, and the plot zooms to it (`view_get` with that range). A press and release in place is a click, which moves the cursor; a drag never also moves it. Pointer events on uPlot's overlay read the overlay's box at each event (F-179).
- **Alternatives.** Every drag has one that needs neither a drag nor a pointer: a "Plot view" toolbar (React Aria Toolbar) with Zoom in, Zoom out, Reset zoom, Pan left and Pan right. The same commands come from the keyboard (`view.zoomIn` Ctrl+Plus, `view.zoomOut` Ctrl+Minus, `view.zoomReset` Ctrl+0; Cmd on macOS) and from the palette (`view.panLeft`, `view.panRight`, unbound).
- **Behaviour.** Zooming halves or doubles the view around the cursor when it is in view (it keeps its place), else around the middle. Panning moves a quarter of the view and stops at the data's ends. The shown range is visible text ("Showing time (s) from 0 to 99.9") and is announced politely when it changes.
- **Targets.** Every toolbar button is at least 24 × 24 CSS pixels (WCAG 2.5.8; the controls' `--row-default` and `--target-min`), checked by an E2E test.

**As built (B05-T03): the spec editor.**

- **One spec store.** The app core sends no event when the spec changes, so the UI keeps one `SpecStore` (`apps/desktop/src/spec/store.ts`). Every reply that carries the spec (`spec`, `spec_patch`, `history`) updates it, and every view that shows or edits the spec goes through it: the editor, the inspector (B05-T02), Undo and Redo. Rust stays authoritative; the store is a projection with a revision count. No IPC command or event was added.
- **The Spec tab.** A CodeMirror 6 editor (`@sonarithm/ui/code-editor`) with the JSON grammar. It is one Tab stop: Tab and Shift+Tab leave it, because Tab is not indentation. It is named "Spec (JSON)", and its description is a summary line above it ("1 error, 0 warnings, 0 notes."), except with speech off, when the line is only on the page (keyboard §5.9). When the spec changes elsewhere, the editor shows the new text, unless it holds edits not yet applied: then it keeps them, says so for each such change (a burst once more), and offers "Load the current spec". Loading it is one edit in the editor, so text undo brings the unapplied edits back; the focus moves to the editor and the load is said.
- **Live diagnostics.** `spec_validate` runs 400 ms after typing stops, and a reply for an older text never replaces a newer one. Whenever the latest check is of another text (an Apply's compile or an inspector patch that finished while typing went on), the text in the editor is checked again. A check whose request fails says "Could not check the spec." in the summary and runs again at the next change. Diagnostics carry JSON pointers; the UI places them with CodeMirror's JSON parser (`pointer.ts`): a member is its key and value, an array item the item, a missing key the nearest part that exists, and `SNR-SPEC-001` the first syntax error. Validation never speaks. The marks are never colour alone (DL-X08): an error is a solid underline with a cross in the gutter, a warning dashed with a bar, a note dotted with an i.
- **Reaching diagnostics.** F8 and Shift+F8 move the caret to the next or previous diagnostic, in turn even when several share one place, and announce it: "Error, line 10, column 11. SNR-SPEC-070: The data has no field "tempx". …". The Status region's Diagnostics tab is a React Aria GridList of the latest check (live validation, an apply or a compile) of the text now in the editor (otherwise it says "Checking the spec."; an empty editor clears it), each row with its severity in words and a shape, its code, message and place; Enter on a row goes there in the editor and says it the same way.
- **Apply.** Primary+Enter sends `spec_set` (one undoable edit) and then `compile`, and says the outcome: "Spec applied. Compiled 1 track, 12.5 seconds.", "Spec applied, not compiled: 1 error. First: …", "Spec applied, but it could not be compiled: …" when the compile could not run at all, or "Spec not applied: …" (the last two assertive). The editor's text undo history starts again as soon as `spec_set` succeeds, before the compile, so typing during the compile stays undoable. Apply with no change records no history entry: `spec_set` with the text the spec already has returns no undo token and leaves the session saved.
- **Format** (Shift+Alt+F) re-indents by the JSON parser's tokens, copying each as written, so a seed above 2^53 keeps every digit and duplicate keys stay for the validator; text with a syntax error is left as it is, with the caret at the error.
- **Kept across tabs.** Once opened, the Spec tab stays mounted (React Aria's `shouldForceMount`, hidden and inert while another tab shows), so unapplied edits and their undo history survive a tab switch. A part that fails to load (the editor, the Diagnostics list) says so in its tab, in words, and a command that needs the editor then says "The spec editor is not available" rather than waiting for it.
- **Two undo histories, never confused.** Inside the editor, Primary+Z and Primary+Y undo and redo typing while there is typing to undo, and say "Undid a text edit."; with none left, the key reaches the app. Outside the editor, and then, Undo and Redo step the app's one history (`history_undo`, `history_redo`), which also holds chart-point corrections (C02-T11), and say which they stepped: "Undid spec change: Set spec" for a spec edit, "Undid correction: Correct Series 1#3 to 50" when the reply carries `corrections`, or "Nothing to undo.".
- **Completion** comes from the generated JSON Schema (`schemas/sonarithm-spec-0.4.schema.json`; a test checks it is the newest): the keys an object may still take, with their descriptions, and the values a key allows. It opens only on request, with Primary+I, never on its own while typing, because a popup interrupts speech (INFER, OD-30). Preferences › Spec editor › "Show completions while typing" (`editor.autoComplete`, 12 §3) turns opening while typing on. Ctrl+Space is never bound (KB-04).
- **Keys the app owns.** Apply, the diagnostic steps, Format (Shift+Alt+F), completion and the search panel (Primary+F) are registry commands in the `editor` scope, so the palette lists them and they can be remapped; CodeMirror keeps its editing and selection keys. A key CodeMirror handled stops at the editor, so a global command bound to the same key never runs as well.
- **Loaded on demand (PB-07).** The editor, CodeMirror, the JSON parser, the schema and the Diagnostics list load when their tabs first open (`@sonarithm/ui/code-editor` and `@sonarithm/ui/diagnostic-list` are separate entry points). The start-up bundle grew by 14 kB (5.5 kB gzipped) for the store, the commands and the strings; an E2E test checks that no CodeMirror module loads before the Spec tab opens.
- **CSP.** CodeMirror adds one `<style>` element. It gets the page's style nonce: `index.html` holds `<meta property="csp-nonce" nonce="__TAURI_STYLE_NONCE__">`, which the host replaces with a fresh nonce on each load and adds to `style-src` (tauri-utils `STYLE_NONCE_TOKEN`); `EditorView.cspNonce` passes it on. The CSP keeps `style-src 'self'` with no `'unsafe-inline'`.

**As built (B05-T02): the inspector.**

- **What will sound.** The Inspector region shows the spec as the compiler reads it: `spec_effective` ([ADR-0017 "Spec effective values"](../decisions/0017-ipc-protocol-v1.md#spec-effective-values)) gives the spec with the compiler's own defaults written in, which values were defaults and their rules, NUMISONA's concept table and each channel's limits from the validator. The spec store asks again after every reply that changes the spec. No default, limit or concept is copied into the UI (AGENTS rule 5).
- **Sections.** A React Aria `DisclosureGroup`; each title says what it holds first and the engine second (engine-identity §7): "Mapping, NUMISONA" (per track: mark; per written channel: data field, range low and high, polarity, scale and pitch space), "Data concepts, NUMISONA" (a concept per field), "Context cues, AUDAXIS" (ticks, reference tone, pace), "Music, AXONOTE" (instrument, and in Presentation mode the scale; C04-T09) and "Mode" (the mode switch, B05-T06). Engine tiles wait on the brand assets (OD-03).
- **Values with units.** Ranges and the pace are `UnitNumberField`s (`@sonarithm/ui`, #389): spin buttons built from React Aria's `useSpinButton` and `useField` hooks (F-230). The value shows with its unit symbol ("1,400 Hz") and is said with the unit in words (`aria-valuetext` "1,400 hertz"); typing takes it with or without the unit, with SI prefixes ("1.2 kHz" commits and is announced as "1,200 hertz"), and in the words that the field itself shows or says, such as "7 points per second" or "60 MIDI" (F-391); Up and Down step, PageUp and PageDown take ten steps; the channel's limits are on `aria-valuemin` and `aria-valuemax` and, with any default, in the description ("20 Hz to 20,000 Hz. Default (SDR-08)."). An entry that is not a number in the unit is kept, marked invalid with the reason in words, and the value stays the last valid one. Polarity is a single-choice toggle group (Automatic, Positive, Negative) with its effect in words ("Polarity negative: higher values sound lower.").
- **Edits.** Each change is one `spec_apply` patch with a label ("Set Pitch range"), so Undo names it. A value that came from a default says "Default (SDR-08)."; overriding it adds the key, and "Reset … to default" removes it, as one labelled, undoable edit, announced "Reset to default: Pitch polarity.". Reset first moves the focus to the setting's own control, because the button goes away with the edit. Whole-number channels step by one, an exclusive minimum is one step above it, steps land on the step's decimals, and a typed value outside the limits or not whole is kept as the nearest allowed one and said ("Set to 20 hertz, the nearest allowed value."). An edit the app core refuses is said once (assertive); a diagnostic at a control's pointer shows beside it.
- **Older specs.** A spec migrated in memory is shown read only, because its pointers differ from the session text's.
- **Mode (B05-T06).** The Mode section is a radio group (Analysis, Presentation, Monitoring), described by the chosen mode's effect and "Default (SDR-36)" when it is the default. A choice is one `spec_apply` edit; the palette's `spec.modeAnalysis`, `spec.modePresentation` and `spec.modeMonitoring` do the same, and do nothing when the mode is already set. The app core says each change with `E-MODE` and logs it ([ADR-0017 "Mode changes"](../decisions/0017-ipc-protocol-v1.md#mode-changes)), whatever made it (the inspector, the palette, the spec editor, undo), so the UI adds no speech. The Status region always shows the mode as plain text ("Analysis mode"). A radio, checkbox or range keeps its own keys, but Primary+Z there is the app's undo, since there is no typing to undo.

**As built (B05-T05): the export dialog.**

- **Opened by** `file.export` (Ctrl+E, Cmd+E) and the palette: a modal "Export audio" with the format (WAV or FLAC, 24-bit), the file, the sample rate (the spec's, 44.1, 48 or 96 kHz), the WebVTT cue sidecar (on by default, A11Y-24) and "Keep the rendered level" (off: the app core normalizes loudness). MIDI joins when C04 adds it to `ExportRequest`.
- **The file** comes from the OS save dialog ([ADR-0033](../decisions/0033-native-save-dialog.md)). The UI passes its path straight to `export_render`, which canonicalises and checks it; only the file's name is shown or said. A cancelled save dialog changes nothing and says nothing; a new format clears a file chosen for the old one. The suggested name is the dataset's without its extension (`rain`, so `rain.wav`). When the UI adds the extension to a typed name, the OS dialog asked about another name, so it sends `overwrite: false`; an existing file is then refused (`SNR-APP-023`) and an alert dialog asks "take1.wav already exists. Replace it?", with Cancel as the default (ADR-0033 amendment).
- **Focus is never lost.** The progress bar shows as soon as a file is chosen ("Not started"). Export and Cancel export act and move the focus to it in one step, so neither keeps the focus while disabled, the bar already shows the new state (F-309; NVDA still reads the old one first, F-390), and a held Enter repeats on the bar, not on a button that would cancel. After an export, Export runs again with the same file.
- **The `export` machine** (`apps/desktop/src/export/machine.ts`) mirrors the job: `idle` → `choosing` → `ready` → `starting` → `running` → `finished` | `failed` | `cancelling` → `cancelled`, and `starting` → `confirming` → `starting` (Replace) or `ready` (Cancel) for a file that exists. It moves past `starting` only on the app core's reply and the `jobs` channel's events for its own job, and sends nothing itself. A model-based test walks every event sequence up to six long with XState's pure `transition` and checks its invariants.
- **What is said.** The start once ("Exporting temps.wav."); never each progress step: the progress bar shows its percentage as text and is read on demand (A11Y-17); the result once, with length, sample rate and loudness ("Exported temps.wav: 1 minute 31 seconds, 48 kilohertz, -16.1 LUFS. Cues in temps.cues.vtt."; T-11); a failure at once (assertive) with its cause; a cancel ("Export cancelled."). Closing the dialog leaves a running export to finish, and its result is still said.

**As built (C03-T08c): functions, part 3.**

- **Insights.** Quick spec over a function dataset adds the facade's own analysis block (`sonarithm::function_analysis()`, which `function_spec` also uses), so the function's critical points are navigation-tree insights and play as earcons. The explorer's N and Shift+N step through them, and the critical-point list marks the one under Rust's one cursor. Quick spec over other data is unchanged.
- **Values and the step in "New function…"** (C03-T08). They use what `function_check` and `function_open` had already: `variables` and `step`. The page offers a value for a name when the check stops at it with `SNR-ENG-401` and its span (`apps/desktop/src/function/variables.ts`), and sends only the names that are in the expression. The app core puts the values into the summary, the spoken text and the dataset's name (`Function::title`), so that two functions that differ only in them can be told apart.
- **The typed k** (F-326). The calculator keeps one k for each dataset, in the page's memory, and shows a readout only for the dataset that it is of.
- **Making an audification** (F-324). While the session spec has no audification track that reads this dataset, the calculator has the button "Make an audification". The page writes the spec (`audifySpec`: the dataset and one `audify` track with the readout's k; the app core picks the series and the time field, as for the readout), sets it with `spec_set` as one undoable edit and compiles it, as "Make the sound" does: when no sound can be made, the edit is taken back.
- **Applying k.** Then Apply takes the button's place. It writes the readout's k to the track: `/tracks/<i>/audify/k`, as one undoable `spec_apply` through the spec store (B05-T03), so the editor and undo agree, and compiles the spec, so the track plays at the k that is said. The Inspector's other controls do not compile. While a live stream is heard, neither does Apply. With several such tracks, a Track select comes first. For a k that will not compile there is neither button, and visible text says why. Success is said once, politely; a refusal is said assertively.

**As built: from data to a first sound.**

- **Choose what to hear** (`data.quickSpec`, keyboard §5.15) is the UI of `spec_quick`: it sends the dataset's ID, the value and the x field, then `compile`, through the one spec store. It offers only what the `line-overview` template can bind: a field with numbers, along another with numbers or dates. A table with a single number field cannot be bound, so the dialog says so and sends nothing. The app core leaves the template's rate out of the spec (B05-T10): it is the default anyway, 3 points per second (SDR-19), and stated it would win over the rate of the listener's profile (ADR-0020 §3).
- **Before a compile** the app core refuses to play (`SNR-APP-004`), to explore (`SNR-APP-090`) and to export. The UI says why and what to do; it no longer swallows those refusals.
- **The mock host refuses the same** (F-291): `apps/desktop/src/e2e/mock-host.ts` plays, explores and exports only after a successful compile. An E2E test about something else declares `__SONARITHM_MOCK_COMPILED__`, a session whose user has already chosen.
- **Not yet:** Undo, Redo and the Inspector's edits change the spec but do not compile it, so Play keeps the last compiled sound until the spec is applied in the Spec tab.

## 4. Security model

| Control | Setting |
|---|---|
| Content Security Policy | `default-src 'self'`; no remote scripts or styles; `connect-src` limited to the IPC origins (`ipc: http://ipc.localhost`, without which binary IPC silently falls back to JSON, F-042); no `unsafe-eval` or `unsafe-inline`; `object-src`, `base-uri`, `form-action` and `frame-ancestors` closed (`apps/desktop/src-tauri/tauri.conf.json`) |
| Navigation | The host refuses every navigation away from the bundled UI's origin (`navigation.rs`, NFR-04 tests) |
| Browser accelerator keys | Off: WebView2's `AreBrowserAcceleratorKeysEnabled` is set to false and read back in the smoke test ([ADR-0025](../decisions/0025-unsafe-register-desktop-host.md)); a page-level guard covers every webview (keyboard §12.3) |
| Remote content | None. The app never loads remote URLs in the webview |
| Tauri capabilities | Minimal permission sets per window. **No shell plugin.** File system access only through user-initiated dialogs, and only for paths the user chose. **2026-11-26 (B05-T05):** the one plugin is `tauri-plugin-dialog` with `dialog:allow-save` only, for the export dialog's file; any further dialog permission or plugin needs an amendment of [ADR-0033](../decisions/0033-native-save-dialog.md). **2026-12-06 (C01-T13, ADR-0033 amendment):** `dialog:allow-open` too, for one file (no folder, no multiple selection), whose path goes to `dataset_open`'s checks. Files dropped on the window reach the UI as the host's `files_dropped` event, with no event permission |
| IPC validation | Every command validates its inputs in Rust and returns typed errors. No path traversal from UI-supplied strings |
| Updates | Tauri updater with signature verification (cannot be disabled). Keys held by two custodians ([ci-cd](../engineering/ci-cd.md)) |
| Network | Off by default. Stream sources and opt-in cloud features ask for explicit, per-action consent. A **network-deny integration test** runs in CI (B01) |
| Untrusted files | Parsers are fuzzed. Importers run with size and time budgets. ML models are loaded only from the app's model directory with checksums |

## 5. Persistence

| Data | Location | Format |
|---|---|---|
| Settings | OS app-config dir (`tauri::path`) | JSON, schema-validated, versioned |
| Profiles | App-config dir `/profiles` | JSON (portable) |
| Projects | User-chosen path | `.sonarithm` bundle ([12 §4](12-cross-cutting-concerns.md#4-project-file-format), [RFC-0002](../rfcs/0002-project-format-v1.md)); the recent list in the app-config dir (`recent-projects.json`) |
| Autosave and crash recovery | App-data dir `/autosave` | The newest 5 bundles, at most one every 30 s while there are unsaved changes, 2 GiB in all (TODO(verify) in B05-T07), in a folder of the running session's own; that folder is emptied by a save or a clean exit. The newest one of a session that ended badly is offered on the next start and kept until the user answers ([RFC-0002 §15](../rfcs/0002-project-format-v1.md)) |
| Logs | App-log dir | Rotating text logs, local only ([12 §2](12-cross-cutting-concerns.md#2-logging-tracing-and-observability)) |
| Model weights (D04) | App-data dir `/models` | Downloaded on explicit request, checksummed |

**As built (B05-T04).** `sonarithm-app::project` reads and writes bundles ([ADR-0018](../decisions/0018-project-format-v1.md)). A save writes the whole bundle to a temporary file, flushes it and renames it over the old one, the same crash-safe write as settings. Opening checks every member against the manifest's SHA-256 before using it, reads embedded Parquet in place from the stored member (a positional reader per column chunk; no copy of the member in memory, F-141), and opens linked data only when the link resolves, after canonicalisation, to a regular file with a data extension whose fingerprint matches; otherwise the dataset is listed as unavailable with a warning that names the file alone. The protocol names projects by file name: `project_recent` lists file names with an index, and `project_open_recent` opens by that index, so no folder reaches the UI (ADR-0017 §7). Editing commands mark the session unsaved and write an autosave when the last one is 30 s old; `App::shutdown` removes the autosaves, so only a crash leaves them for `project_recovery`.

**Changed (B05-T09, 2026-12-26).** A thread of the app core writes the autosaves, so the last change is written too and a command never waits for one. Save keeps each dataset stored as it was and refuses to copy or link data the user was not asked about. The window's close button asks the UI (`close_requested`, `close_window`), and a window closed without the UI's answer keeps the autosaves ([ADR-0017](../decisions/0017-ipc-protocol-v1.md) "Project state, saving and closing").

## 6. Packaging

| OS | Artifacts | Signing (C06) |
|---|---|---|
| Windows | NSIS installer + MSI | Azure Artifact Signing if eligible, otherwise an OSS signing service ([ci-cd](../engineering/ci-cd.md)) |
| macOS | DMG + app bundle (universal) | Developer ID + notarization |
| Linux | AppImage, .deb, .rpm; Flatpak later | AppImage GPG signature |

## 7. Startup sequence (target ≤ 2 s cold)

1. Rust initializes the logger, settings, the profile and the audio backend (device opened lazily on first play, so start-up is never blocked by audio drivers).
2. The webview loads the bundled UI. The UI requests the session state.
3. If autosave exists, recovery is offered. Otherwise the app opens the last project or an **empty workspace** with keyboard focus in the data tree. There is no splash screen and no marketing panel ([design-language](../design/design-language.md)).
4. The first-run experience offers the built-in tutorial (B07) as a single, dismissible, accessible prompt.

**Start-up arguments (B04-T02).**

- With `gpu` set to `highPerformance`, the host builds the window with WebView2 browser arguments: wry's defaults (`--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection`) plus `--force_high_performance_gpu`, because passing arguments replaces the defaults.
- **Fallback.** WebView2 refuses arguments that differ from a running instance's on the same user-data folder: a second window, or the last run still closing. If creating the window fails with the switch, the host builds it once more without it. The UI then says, and shows in the Status region, that the setting applies after a full restart. The setting never stops the app from starting.
- The start-up facts reach the UI through the window's initialization script (`window.__SONARITHM_START__`), as the smoke configuration does.
- **Smoke runs never hang silently.** A classic script, `public/smoke-guard.js`, loads before the app's modules. In a smoke run it sends a failing report if a page error comes before the run starts, or if the run has not started after 60 s (a module that fails to load runs no code). Once `runSmoke` starts, its watchdog fails the run after 120 s and names the check still waiting, with the checks done so far. CI's step limit is 5 minutes.

**As built (B01-T08): devices, volume and stop all audio.**

- **Stop all audio.** `transport.stopAll` (Ctrl+Period, Cmd+Period) calls `stop_all` from every region and inside dialogs; it stops sonification, earcons and self-voicing, and never moves the focus. In the render graph it acts in the next block and fades over 20 ms (sound-design §5). Output is silent after one block, the fade and the limiter's 2.1 ms look-ahead, about 28 ms at 48 kHz and 256 frames: inside T-13's interaction budget, though the plan's "within one audio block" wording is stricter.
- **Preferences.** `app.preferences` (Ctrl+Comma, Cmd+Comma) opens a Preferences dialog. Its Audio section picks the output device (`devices_list`, `device_select`), which pauses a sound that plays and says so (F-304). An output that is refused, such as one unplugged since the dialog opened, is said and shown under the select, the old choice stays, and the list is read again. It also sets the sonification volume from −60 to 0 dB (`settings_set`), said in decibels. `settings_set` replaces every setting, so the UI has one function that uses it, `changeSettings`: it reads the settings as they are now, changes only what the person changed, and saves. Every UI command that changes settings (also `modality_toggle`, `choices_reset` and `device_select`) waits for the one before it, so none is undone between that read and that write ([F-235](../research-paper/findings-log.md)).
- **Profiles (B05-T10).** `app.profiles`, also reached from Preferences, has the listener's own preferences: the presets, profiles of one's own, import and export ([keyboard §5.19](../design/keyboard-and-navigation.md#519-profiles-b05-t10)).
- **The volume is SONARITHM's own level.** It is the render graph's master gain, and no audio backend has a system-volume API; the dialog says so in words.
- **Device messages.** Device changes and losses are app-core announcements (Fluent `announce-audio-device-changed`, `announce-audio-lost`), so the existing announcement feed speaks and logs them.

**As built (B01-T07).**

- **Start-up never waits for a driver.** The app core loads its settings and answers requests without calling the audio driver; the device opens on the first play. A scenario checks this with a null driver that takes 2 s per call: start-up and the first requests finish sooner, and only the first play waits.
- **Focus on start.** Once the app core answers, the focus lands in the project region: on its first control, which is the project tree once it holds one, otherwise on the project's name. The focus is never on a whole region, all of which NVDA would read before anything else (F-308). The splitter at the region's edge belongs to the frame and is never that first control, at the start or with F6 (F-236). In Narrow it lands on the workspace, which is shown first (design-language §4.3). It moves only if nothing has the focus yet. There is no splash and no dialog in the way.
- **PB-07.** The smoke run measures from the host's start to the first focus in a region, and reports it as `pb07` without gating. ci.yml runs a debug build, and desktop-nightly a release build of the installed app. The origin is read before the smoke fixture is written, so the number is an upper bound, and the operating system's process creation before `main` is not counted.
- **App Nap** (macOS) handling for the control and telemetry threads waits on HP-03, which checks whether F-041's message timing suffers under App Nap.
