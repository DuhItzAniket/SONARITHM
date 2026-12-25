# 2026-12-26: the project UI, app core and host part (B05-T09)

Branch `b05-project-ui`, with the spec editor's fixes merged from `b05-on-next` 8e9683e0. **None of the Rust here has been compiled or run:** it waits for the build slot.

## Done

- The amendments: [ADR-0017](../../decisions/0017-ipc-protocol-v1.md) "Project state, saving and closing", [RFC-0002 §15](../../rfcs/0002-project-format-v1.md), a note in [ADR-0033](../../decisions/0033-native-save-dialog.md) and [09](../../architecture/09-desktop-app.md). Approved by the coordinator, with its conditions.
- App core: `project_get`, `project_data_choice`, `project_changed`, `overwrite` on `project_save_as`, `SNR-APP-101`, and the new fields of `ProjectSummary`.
- `crates/sonarithm-app/src/autosave.rs`: a folder and a lock for each session, the newest autosave of each crashed one, and the thread that writes them.
- Host: `close_requested`, `close_window`, the 5 s rule and the window's title.
- Tests: `crates/sonarithm-app/tests/project_ui.rs` (14), one each in `settings.rs` and `app/projects.rs`, two in `project.rs`, five in `src-tauri/src/close.rs`; `contract.rs` and `projects.rs` follow the new recovery rules.

## Decided while writing

| Question | Answer |
|---|---|
| Can a project hold embedded and linked data? | Yes. `storage` was always per dataset; only the writer treated it as one choice. Each dataset now keeps its own, so no rule had to be picked |
| Is there a guard for two copies of the app? | There was none. A session's folder is locked while it runs (`File::try_lock`, Rust 1.89); a locked folder is never offered, pruned or deleted by another copy |
| Where does Save ask about new data? | `project_save` refuses with `SNR-APP-101`; the UI asks and sends `project_data_choice`. The project has a file, so the user is not asked where to save |
| Data that came from no file (a chart image, recovered work) | It cannot be linked. `canLink` tells the dialog, so that "link" does not promise what will not happen |
| What if the app ends without the question? | The work is autosaved and kept. Before, any orderly exit deleted it, signing out included |

## Found on the way

- Save as recorded a data choice for a project without data, so data opened later would have been stored unasked. A test covers it.
- A Save as that failed had already renamed an untitled project. It changes nothing now.
- A linked dataset that is unavailable kept its link as written, relative to the project's old folder, so Save as to another folder broke it for good. The link is now written again from the new folder, in autosaves too; one that cannot be (another drive) is left out and the file named (RFC-0002 §15).

## Next steps

1. With the build slot: build, clippy, the tests above, `cargo xtask codegen` for the types and the error-code reference.
2. The UI on the generated types: `close_requested` first, because until the UI answers it the window closes only on a second request 5 s later. Then the dialogs, Open recent, recovery, relinking, the title and the Project region, with E2E in Chromium and WebKit.
3. Check on a built app: signing out on Windows, Cmd+Q on macOS, two copies at once, and a screen reader.
