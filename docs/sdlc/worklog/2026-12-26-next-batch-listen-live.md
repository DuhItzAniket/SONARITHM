# 2026-12-26: The batch after #545, joined and tested (B06, B05, A04, A05)

> **Date(s):** 2026-12-26. **Phase:** B06, with parts of A04, A05, B01, B05 and C05. **Author:** maintenance session, written by an AI agent (Claude) from the written results of the AXONOTE, CURVASONA and B05 sessions, not yet reviewed; no pushes.
> **Related:** [worklog conventions](README.md) · [status](../status.md) · [v0.4.0 checklist](../releases/v0.4.0.md)

## Context and phase

- The lanes' branches were joined locally in `next-batch`, on main after #545 (94c0a64d). Tested commit: **`9573900a863f3acce049b0fc0eba490f3baab6d6`**. After it, only documents changed.

## What was done

- **"Listen live"** (B06-T06): the [app core](2026-12-26-c05-listen-live-core.md) and the [UI](2026-12-26-listen-live-ui.md).
- **Files:** followed CSV files [keep their columns](2026-12-26-followed-csv-columns.md) (F-253, F-256), and numbers such as `1,234` [stay text](2026-12-26-ambiguous-thousands.md) where the comma is unsettled (F-254, F-255).
- **Desktop app:** the playhead in the plot, a chart explorer that answers every question, the list of open data with Show and Close (F-300 to F-303), and [settings notices](2026-12-26-b01-t08-settings-notices.md).
- **Audio engine:** a new output [starts at the volume that is set](2026-12-26-loud-start.md) (F-310).
- **Maintenance:** [PB-10's memory probe and the link check](2026-12-26-pb10-probe-and-links.md); the browser tests in CI run in three parts.

## Checked on 9573900a (Windows)

| Check | Result | By |
|---|---|---|
| Workspace tests, desktop host included | 1,913 passed, 9 skipped | AXONOTE |
| Clippy, docs, doctests, formatting, dependency rules, codegen, codes | Pass, nothing to regenerate | AXONOTE |
| Golden audio; replication files | 51 of 51 identical; 129 of 129 match | AXONOTE |
| No-allocation tests | 2 of 2 pass | AXONOTE |
| Frontend unit tests; CI script tests | 343 and 52 pass | AXONOTE |
| Python wheel; MSRV 1.89; WebAssembly | 28 tests pass; both pass | CURVASONA |
| Browser tests, Chromium and WebKit | 672 passed, 2 skipped, 0 failed | B05 |
| Real app (test files) | Pass: the first sound at the set volume, `1,234`, linked projects, a live stream with gaps, one row a minute | B05 |

- Not repeated on this commit: on 83940ca2, the real app also passed a clock that starts again, a cancelled start, "Choose what to hear" while listening, an event and an alarm. On 9e93bdfc, fuzzing `csv_read` and `stream_line` gave no crash.

## Not tested

- A screen reader, and a person listening. The real-app runs read the app's meter and its announcement log.
- macOS and Linux, and Firefox. CI follows with the PR.
- The 60-second soak on this commit.
- A real sensor, and any live stream other than a file, in the real app.
- PB-10's runs for v0.4.0.

## Decisions

| Decision | Why | Record |
|---|---|---|
| A project saved by this version, with a file linked whose numbers have an unsettled comma, opens without repeating the warning in v0.4.0 | The data is not wrong, and it is in the known issues (coordinator) | F-254; [release notes](../releases/v0.4.0-notes.md) |

## Next steps

- [ ] The PR for this batch, and its CI on macOS and Linux (coordinator).
- [ ] PB-10 on HW-01, with and without `--skip-dense` (B05-T07).
- [ ] A person listens to a live stream (HP-21), and tries it with a screen reader.
- [ ] `deps-2026-12` on main after this batch.
