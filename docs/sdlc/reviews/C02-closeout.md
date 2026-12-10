# C02 close-out: exit checklist and evidence

> **Status:** Draft (2026-12-10), written by an AI agent (PLOTSONA session) for the coordinator session. No decisions are asked for. What is left is the owner's screen-reader checks (HP-22) and a green CI run of the integration PR.
> **Related:** [roadmap C02](../../planning/roadmap.md#c02--plotsona-raster-digitizer-with-human-correction) · [C02 tasks in the plan](../../planning/implementation-plan.md#c02--plotsona-raster-digitizer-with-human-correction) · [status: C02 tasks](../status.md#c02-tasks) · [ADR-0022](../../decisions/0022-clean-room-raster-digitizer.md) · [RFC-0005](../../rfcs/0005-chart-correction-file.md) · [ADR-0017 "Raster calibration", "Chart points and edits"](../../decisions/0017-ipc-protocol-v1.md)

C02 is the raster digitizer with human correction. Every task is done or closed by decision. The exit criteria hold on local runs. Two things stay open, and neither is a code task: the owner's HP-22 checks of the two Gate U screens, and CI on the integration PR (#528), which the coordinator is diagnosing.

## 1. Exit criteria

The roadmap sets two exit criteria; the plan adds Gate U for T10 and T11, and HP-22.

| # | Criterion (source) | Evidence | Where it runs | State |
|---|---|---|---|---|
| E1 | "Median relative error ≤ 2% on a raster corpus of clean line and bar charts" (roadmap; C02-T08) | `accuracy::raster` holds every clean line and bar render of DS-007's raster part to the bar: 0.14 % median per render at worst, RMS-F1 0.994 ([F-183](../../research-paper/findings-log.md); [benchmarks log](../../research-paper/benchmarks-log.md), C02 rows). #516 removed 12 axis misreads without moving a clean score (F-242). The spec path's plot-area order is neutral on the corpus (F-244, #518 closed by documentation) | CI job `chart-accuracy`; locally at integration step 4 (89891330, 2026-12-07): 4 accuracy tests passed, no failing row | **Met** |
| E2 | "Every estimate is labelled in the description and the table" (roadmap; C02-T09) | Series and segments of estimates say so at every verbosity; a series names its lowest-confidence stretch relative to itself (OD-07; F-184; #413). The table shows each value's provenance in the words speech uses (B04-T05), and so does the Points tab (C02-T11), with the confidence always sent (rule 7). The overlay marks a point by its class, not by whether it has a confidence | Snapshots at terse and verbose (C02-T09); the points E2E (T-17) | **Met** |
| E3 | Gate U for T10 and T11 (plan) | T10, the calibration dialog: merged (#517). T11, the correction view: integrated locally (step 4, 89891330) and in the integration PR #528 | Local, 2026-12-07: clippy, nextest (458 in the touched crates), doctests, check-deps, `cargo deny`, frontend lint, typecheck and tests; calibrate and points E2E 8/8 in Chromium and in WebKit | **Met locally**; #528's CI pending (§3) |
| E4 | HP-22, "NVDA and Narrator checks of the Stage C screens: … calibration and point entry, correction view" (plan) | The scripted tasks exist: T-16 (C01-T13) and T-17 (C02-T11) in the [task suite](../../design/accessibility-conformance-plan.md#32-scripted-task-suite) | Owner, with NVDA and Narrator | **Open** (owner) |

## 2. Tasks

| Task | State | Evidence |
|---|---|---|
| C02-T01 Clean-room procedure | Done (#361) | ADR-0022; sources register |
| C02-T02 Raster core | Done (#391) | Pixel budget before decoding; fuzz target |
| C02-T03 Colour masks and lines | Done (#395) | 0.15 % median on the line corpus |
| C02-T04 Bars, histograms, points | Done (#399) | Bars within 0.11 %; every scatter marker counted |
| C02-T05 Checks and confidence | Done (#403) | The 10 §3.1 checks as diagnostics |
| C02-T06 Corrections | Done (#406, #420) | RFC-0005 (ADR-0026); `corrections_read` fuzz target |
| C02-T07 OCR of tick labels | Deferred to D04 | OD-23, owner decision 2026-11-28; the exit does not need it |
| C02-T08 Raster corpus and harness | Done (#421) | E1 |
| C02-T09 Estimates in speech and text | Done (#413) | E2 |
| C02-T09b Experimental timbre | Done (#419) | RFC-0006 (ADR-0027); golden case `low-confidence-timbre` |
| C02-T10 Calibration dialog | Done (#517) | E3 |
| C02-T11 Correction view | Done locally (integration step 4) | E3; awaits #528 and HP-22 |

## 3. What is left

**For the owner (HP-22).** With NVDA, then Narrator, on the installed build:

1. **T-17, the correction view:** open a chart (C01-T13's "Open…", or "Open chart image…" and a calibration), find a low-confidence point, hear it, correct it, and hear it said as edited. Check that the table and overlay stay on one point. Check that an export over an existing file asks first, with Cancel as the default.
2. **The calibration dialog** (keyboard §5.11): move the crosshair, add anchors, hear each axis's check, and read the chart. Cancel during a slow read should say "Read cancelled".

**For the coordinator.**

- **CI on #528:** frontend-browser, pr-title and network-deny on macOS failed, and the coordinator is diagnosing them. If the browser failures are in the calibrate or points E2E, PLOTSONA fixes them. The local runs above are on Windows (Chromium, WebKit); Firefox doesn't start on this machine (an owner item).
- **Status:** once #528 is green and merged, C02-T11 becomes Done with its PR, and C02 waits only on HP-22.

**Follow-ups that are not exit items.**

- The vector-chart overlay (C02-T11 follow-up in the plan): it needs its own review (CSP, scripts inside SVG).
- Area charts are reported, not extracted (#519).
- A palette command that moves the focus could lose it to the palette's own focus restore, about one run in six (found by C01-T13's E2E; first thought to be an explorer re-render, which it was not). Fixed on `fix/explorer-focus` (f1d986d8): the command runs once the focus is back.
- Once pushes resume: the #518 decision note on its GitHub issue.
