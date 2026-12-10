# 2026-12-07: C01-T13, chart import in the desktop app

> **Date(s):** 2026-12-06–2026-12-07. **Phase:** C01. **Author:** PLOTSONA session, written by an AI agent, reviewed by the coordinator session.
> **Related:** [worklog conventions](README.md)

## Context and phase

- Phase: C01 ([roadmap entry](../../planning/roadmap.md)); task C01-T13, chart import in the desktop app.
- Issue(s) / PR(s): none yet. Offline mode: local commits on `feat/c01-t13-chart-import`, stacked on `local/int-plotsona` 89891330 (integration step 4, C02-T11).
- Starting point: the desktop app could not open a file at all. `file.open` had no handler, and `dataset_open` discarded a chart's template spec.

## Goals

- Open or drop a data or chart file; say the extraction summary and keep it in the announcement history; show provenance in the table; open the chart in the explorer with its template.
- Fold in the cross-lane review of 89891330 that fell in this area.

## What was done

- **Opening files:** "Open a data or chart file…" (Ctrl+O) takes a path or the OS open dialog. The ADR-0033 amendment grants `dialog:allow-open`, for one file. A file dropped on the window reaches the UI as `files_dropped`, on the existing subscription. Only file names are shown or said.
- **Charts:**
  - the reply carries `chartSpec`, which reads the dataset by its ID, with no path (rule 9);
  - the UI applies it as one undoable step, so the explorer opens on the chart;
  - the app core says the extraction summary, so the announcement history keeps it (A11Y-24).
- **Found by the E2E and fixed:**
  - a chart read that finishes after Cancel is said as cancelled;
  - the multi-file drop notice is assertive, since the polite summary replaced it unheard.
- **The cross-lane review:**
  - `corrections_export` never replaces a file unasked (`overwrite`, `SNR-APP-023`, an alert dialog with Cancel as the default);
  - the Points palette commands move the focus into the table;
  - two ADR-0017 passages are corrected.
- **Docs:** ADR-0017 "Opening files"; the ADR-0033 amendment; keyboard §5.12 and §5.13; T-16 and T-17 added to the task suite; 09 §4; status; traceability; CHANGELOG.

## Measurements

| What | Value | Conditions | Logged in |
|---|---|---|---|
| Checks at 94a19c93 plus the build fixes | clippy clean; nextest 280/280 (app, i18n, desktop host); typecheck, lint and unit tests clean; open, calibrate and points E2E 14/14 in Chromium and in WebKit | Windows, CARGO_BUILD_JOBS=3 | this entry |

## Next steps

- [ ] Coordinator: integrate `feat/c01-t13-chart-import` (integration step after 89891330), then mark C01-T13 Done in status.
- [ ] Owner: the NVDA and Narrator check of the open dialog and a dropped chart (HP-22).
- [x] A palette command that moves the focus could lose it to the palette's own focus restore, about one run in six. This was first thought to be an explorer re-render, which it was not. Fixed on `fix/explorer-focus` (f1d986d8). Once that is integrated, the T-16 E2E's retry can go.
- [ ] B05's project UI: projects opened through "Open…" are refused for now ("Open projects from Project → Open").
- [ ] Once pushes resume: the #518 decision note on its GitHub issue (see F-244).
