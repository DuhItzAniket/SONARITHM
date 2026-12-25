# 2026-12-06: Lane U, the B06-T06 review fixes and C03-T08c

> **Date(s):** 2026-12-06. **Phase:** B06, C03. **Author:** Lane U, written by an AI agent, reviewed by the coordinator session.
> **Related:** [worklog conventions](README.md)

## Context and phase

- Phase: B06 (B06-T06 stream and monitoring UI) and C03 (C03-T08c, function UI part 3). See the [roadmap](../../planning/roadmap.md).
- Issue(s) / PR(s): none. The owner's offline rule (2026-12-06) allows no pushes or PRs; the work stays in local commits and is verified with the local gate before it is merged into `local/integration`.
- Starting point:
  - B06-T06 had passed review at d42f3fa8, with six findings (maint-decisions).
  - C03-T08b (#498) was on main; T08c waited for the spec editor (#505), now in `local/integration` 634ae95f.

## Goals

- Fix the six B06-T06 review findings, verify the branch locally, and split its WIP into proper commits.
- Write C03-T08c: applying the calculator's k to a track, N and Shift+N over a function's insights, and the T-18 E2E.

## What was done

- **B06-T06**, `feat/b06-t06-stream-ui`: `de5fc242` feat(app), `8528fd93` feat(desktop) and `e1982a5d` docs(adr).
  - Relative seeks: `transport_seek_by`. Every seek is clamped by the app core, and the UI says the reply's position.
  - `stream_offer` reads only text. A file is resolved after consent, and a network host is named in the prompt (`StreamOfferInfo.host`).
  - `stream_set` sets pause and hide in one call.
  - After Stop, the focus goes to a neighbouring stream or the empty text. A double Connect sends the token once, and failed controls are announced.
  - Go to time shows its bounds rounded inwards and takes locale decimals.
  - All three IPC additions are additive and approved; ADR-0017 records them.
- **C03-T08c**, `c03-t08c-function-ui`: `ae2e7866` feat(app) and `6af6cf60` feat(desktop).
  - Quick spec on a function asks for its critical points (F-290).
  - The calculator applies k through `spec_apply`.
  - The mock host answers N and Shift+N over a function's critical points.
  - New E2E: T-18, and applying k.
- **Plans** for the Statistics menu items and C03-T08c are in the shared notes (`lane-u-statistics-menu-and-c03-t08c-plan.md`).

## Decisions

| Decision | Why | Record |
|---|---|---|
| `transport_seek_by`, `stream_set` and `StreamOfferInfo.host`, all additive | The UI's 2 s-old state made seeks wrong; separate pause and resume calls unhid a hidden stream for a moment; the prompt must name a network host | ADR-0017 amendment row 2026-12-06 |
| Quick spec on a function adds `sonarithm::function_analysis()` | A function opened in the app had no insights (F-290); one shared block keeps the facade and the app core in step | Coordinator approval 2026-12-06; F-290 |
| The Statistics menu items wait | CURVASONA's IPC half (the six `NavQuery` tags) is on no branch yet, and generated types are never edited by hand | Plan note |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| Firefox E2E: all 80 tests fail with `spawn UNKNOWN` | Playwright's Firefox 1572 build does not start on HW-01 ("side-by-side configuration is incorrect"); reinstalling did not help, so it is probably a missing Visual C++ runtime | The owner's call (a system install); Firefox stays unverified locally |
| Go to time could show "-0" | `Math.ceil(-1e-9) / 10` is `-0` | `+ 0` normalises it; a unit test covers it |
| Two new stream E2E tests failed | The announcement history sits behind the Streams tab, and focusing Connect raced Cancel's deferred focus | Check the live region; wait for Cancel, then Tab to Connect |
| `run()` went over clippy's 100-line limit | The new stream commands | The stream commands go through `streams_request` |
| T-18 in the mock: N found no insights | The mock's cursor was not on the function yet | The mock explores the last-opened function, as the app core explores the Score's data |

## Measurements

| What | Value | Conditions | Logged in |
|---|---|---|---|
| B06-T06 Rust tests | 303/303 (app, audaxis, i18n); `no_alloc` 7/7 | HW-01, CARGO_BUILD_JOBS=4, 2 test threads | here |
| B06-T06 E2E | Chromium 80/80, WebKit 80/80, Firefox not run | One worker, port 1430 | here |
| C03-T08c function E2E | Chromium 10/10, WebKit 10/10 | One worker, port 1430 | here |

## Next steps

- [ ] Run C03-T08c's Rust half in slot 2: accept the snapshot on the old `spec_quick` first, then fmt, clippy, nextest, the frontend checks and `cargo clean`.
- [ ] Integration step 6: merge `feat/b06-t06-stream-ui` into `local/int-laneu` once checkpoint A passes.
- [ ] The Statistics menu items, once CURVASONA's `NavQuery` IPC half lands.
- [ ] Manual screen-reader walkthroughs (HP-22): stream consent and controls, scrubbing, T-18.
