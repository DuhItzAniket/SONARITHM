---
status: accepted
date: 2026-11-26
decision-makers: ["@DuhItzAniket"]
consulted: ["coordinator agent (Claude Code), under the owner's delegation of ADR approvals"]
---

# 0033 · Native save dialog through `tauri-plugin-dialog` (save only)

## Context and problem statement

Exporting audio (B05-T05, FR-100, FR-101) writes files where the user chooses. `export_render` takes the path of the audio file and checks it in the app core: it canonicalises the path, requires an existing folder, and names only the file in replies, errors and logs ([ADR-0017 §7](0017-ipc-protocol-v1.md)). The desktop host has no way to ask the user for that path: its capability allows the four IPC commands and nothing else, with no plugin ([09 §4](../architecture/09-desktop-app.md#4-security-model)). Project "Save as" and "Open" will need the same thing.

## Decision drivers

* Users choose where their files go, with the operating system's own dialog, which every screen reader already knows (A11Y-29).
* Least privilege (09 §4): file system access only through user-initiated dialogs, and only for the paths the user chose. No `fs` or `shell` plugin.
* Privacy (AGENTS rule 9, ADR-0012): the folder never appears in the UI, logs, manifests or projects.
* Licences (AGENTS rule 8): MIT, Apache-2.0 or another allowed licence, through the whole dependency tree.

## Considered options

* **A. `tauri-plugin-dialog`, with only its `dialog:allow-save` permission.**
* B. A fixed, app-chosen folder (for example `Music/SONARITHM`), with only a file name typed in the app.
* C. A host command of our own that opens a save dialog (through `rfd`, which the plugin also uses) and returns the path.

## Decision outcome

Chosen option: **A**, scoped to the save dialog.

* The host registers `tauri_plugin_dialog::init()`, and `capabilities/default.json` grants `dialog:allow-save` and no other dialog permission (no open, message, ask or confirm).
* The UI calls the plugin's `save()` with a filter for the chosen format and passes the chosen path straight to `export_render`, which checks it as before. A cancelled dialog changes nothing.
* The UI shows and announces only the file's name. Nothing writes the path to a log.
* **Rule:** any further dialog permission (open, message, ask, confirm), or any other plugin, needs an amendment of this ADR or a new one, approved before the code.

### Amendment 2026-12-06: an added extension never replaces a file unasked

> Approved by the coordinator after the maint-decisions review of B05-T05: additive, recorded here and in ADR-0017 ("Export overwrite").

When the user types a name without the format's extension (`take1`), the UI adds it (`take1.wav`). The OS dialog's overwrite prompt then asked about `take1`, not `take1.wav`, so an existing `take1.wav` would be replaced silently.

* `export_render`'s options gain `overwrite` (default `true`, so a caller that leaves it out keeps today's behaviour: the dialog has asked). The UI sends `false` whenever it added the extension itself.
* With `overwrite: false`, the app core refuses an existing file with `SNR-APP-023`, "take1.wav already exists.": the file's name only (ADR-0017 §7). Nothing is written and no job starts.
* The UI asks in a React Aria alert dialog, "take1.wav already exists. Replace it?", with Cancel focused as the default. Replace sends the export again with `overwrite: true`; Cancel (or Escape) goes back to the form with the focus where it was. This uses the UI's own dialog, not the plugin's `ask` or `confirm`, so the capability stays `dialog:allow-save` alone.

### Amendment 2026-12-06: the open dialog, for one file

> Approved by the coordinator under the owner's delegation, for C01-T13 (chart import in the desktop app); recorded with ADR-0017 "Opening files".

Opening a data or chart file needs its path, as exporting does, and the user should get the platform's own dialog for it.

* The capability grants `dialog:allow-open` beside `dialog:allow-save`, and nothing else: still no file system, shell, network, opener or other plugin, and no message, ask or confirm dialog.
* The UI calls the plugin's `open()` for **one file**: `multiple: false` and `directory: false`, with filters for data files (CSV, TSV, JSON, NDJSON, Parquet, Arrow, XLSX, ODS), chart files (SVG, PDF, HTML, PPTX, DOCX) and projects (`.sonarithm`).
* The dialog only hands a path to the app core's existing checks: `dataset_open` canonicalises it, requires a regular file with a data or chart extension, and names only the file in replies, errors and logs (ADR-0017 §7). The UI shows and says the file's name only. A cancelled dialog changes nothing.
* A project chosen there is refused for now, with "Open projects from Project → Open", until the project UI (B05) handles it.
* The capability test's list gains `dialog:allow-open`; its other assertions stay.

### Consequences

* Good, because users get the platform's own dialog, with its keyboard and screen-reader support, recent folders and overwrite prompt.
* Good, because the host gains one narrow permission, not file system access: the UI still cannot read or list files.
* Neutral, because the path crosses from the dialog to the UI to the app core in memory; ADR-0017 §7 already covers paths the UI passes in.
* Bad, because it is the host's first plugin, so it adds `tauri-plugin-dialog`, `rfd` and their platform dependencies to `cargo deny` and `@tauri-apps/plugin-dialog` to the npm licence check (#494); both must pass.

### Confirmation

* `cargo deny check` and the npm licence check pass with the plugin.
* The capability test (`apps/desktop/test/capabilities.test.ts`) reads every capability file and checks that together they grant exactly the IPC commands and `dialog:allow-save`, with no file system, shell, network, opener or other dialog permission. An amendment adds its permission to that test's list.
* The export E2E covers a chosen file, a cancelled dialog and a path `export_render` refuses; since the amendment, also a name with an added extension whose file exists (Cancel keeps it, Replace replaces it) and a name chosen with its extension, which the OS dialog asked about. An app-core test checks that `overwrite: false` refuses an existing file and leaves it untouched.

## Pros and cons of the options

### A. `tauri-plugin-dialog`, save only

* Good, because it is Tauri's own, maintained plugin, MIT OR Apache-2.0, and needs no host code of our own.
* Bad, because a plugin's permission set must be kept as narrow as stated here.

### B. A fixed folder

* Good, because no new permission or dependency.
* Bad, because users cannot choose where files go, and a fixed folder in the user's profile is harder to find with a screen reader than a place they chose.

### C. Our own dialog command

* Good, because the IPC surface stays the four generic commands.
* Bad, because it re-implements the plugin with the same `rfd` dependency and more code to maintain, and ADR-0017's protocol would need a host-only command outside `sonarithm-app`.

## More information

* 2026-12-27 (B05-T10): the open dialog also offers profiles (`.json`), and the save dialog writes them, under the permissions above; no permission is added. `profile_import` and `profile_export` check the path in the app core, and only the file's name is shown. The UI adds no ending to a profile's file name: `profile_export` replaces a file without asking, because the system's dialog has asked about the name as it was typed. Approved by the coordinator under the owner's delegation.
* 2026-12-26 (B05-T09): the capability also grants `allow-close-window`, for the host's own command `close_window` ([ADR-0017](0017-ipc-protocol-v1.md) "Project state, saving and closing"). It is no plugin and no dialog, so the rule above is unchanged. Approved by the coordinator under the owner's delegation. Projects use the two dialogs already allowed.
* B05-T05 design note and the coordinator's approval (2026-11-26); MIDI export joins the same dialog when C04 adds it to `ExportRequest`.
* [09 §4](../architecture/09-desktop-app.md#4-security-model) has a dated row that points here.
