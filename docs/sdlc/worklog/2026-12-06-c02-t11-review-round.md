# 2026-12-06: C02-T11 review round, build and #518

> **Date(s):** 2026-12-06. **Phase:** C02. **Author:** PLOTSONA session, written by an AI agent, reviewed by the coordinator session.
> **Related:** [worklog conventions](README.md)

## Context and phase

- Phase: C02 ([roadmap entry](../../planning/roadmap.md)); task C02-T11, the correction view.
- Issue(s) / PR(s): #517 (C02-T10, merged), #518, #519. Offline mode: local commits only, on `feat/c02-t11-v2`.
- Starting point: the coordinator's review of T11 at b7d3cdc6 (seven items), written but not built.

## Goals

- Fold in the seven review items, build once in a builder slot, and run the points and calibrate E2E in Chromium and WebKit.
- Measure #518, the spec path's plot-area fallback order.

## What was done

- **Edits on stale rows:**
  - each edit carries `was`, and a changed point is refused with `SNR-APP-098`;
  - edit IDs come from a session counter;
  - `corrections_changed` makes the Points tab read its points again.

  The ADR-0017 amendments are additive.
- **Performance:** the encoded image is cached, `image: false` leaves it out, and the calibration is fitted once per page.
- **Memory:** `series_past` checks a one-bit `ColourMask` in place of the decoded raster.
- **Keyboard and screen reader:**
  - presses while busy are ignored, and no focused button is disabled;
  - after a delete the next row takes the focus and both points are said;
  - sorting is said;
  - a selected row off screen is scrolled into view, so the virtualized table renders it.
- **Calibrate dialog:** "Read the chart" stays enabled while reading. Disabling it dropped the focus out of the dialog, so Escape could not cancel.
- Rebased onto `local/integration` 4359795c.
- Codes and codegen regenerated.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| Focusing a points row did not move the cursor | The grid's rows have `aria-rowindex`, not `data-key` | Rows are mapped through `aria-rowindex` into the table's order, as in the dataset table |
| A second Enter on Delete deleted the next point | The refocus request was set after the new points had rendered, so the focus stayed on Delete while the selection moved to the next row | A focus-request counter runs the refocus after that render |
| Cancel during a slow read let the read finish | The disabled Read button dropped the focus out of the dialog | The button stays enabled; `read` ignores a press while reading |
| `run()` and the contract test's list grew past 100 lines after the rebase | The integration's new commands plus the chart-point commands | `StreamOffer` arguments moved to a helper; the list keeps one function, with a reason |

## Measurements

| What | Value | Conditions | Logged in |
|---|---|---|---|
| #518: the anchors' box first against the detected area first | Identical accuracy reports, with no test record moved (1458 tests) | DS-007 raster corpus, Windows, on 4359795c | F-244 |

## Findings to log

- F-244: on the DS-007 raster corpus, the two area orders give the same scores ([findings log](../../research-paper/findings-log.md))

## Next steps

- [ ] Coordinator: review `feat/c02-t11-v2` for the integration step.
- [x] #518 decided (coordinator): neutral measurement, so the spec path keeps the detected area first; both behaviours documented in RFC-0005, doc 10 and the CLI README. Closed by documentation; revisit if a corpus with anchors on inner ticks shows a difference.
- [ ] The `dialog:allow-open` follow-up after B05-T05 (PLOTSONA).
