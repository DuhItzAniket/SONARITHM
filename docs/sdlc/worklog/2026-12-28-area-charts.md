# 2026-12-28: Area charts read from an image

> **Date(s):** 2026-12-28. **Phase:** C02 (#519), after v0.4.0. **Author:** PLOTSONA session, written by an AI agent, not yet reviewed.
> **Related:** F-355, F-356, F-242, [10 §3](../../architecture/10-ingestion-and-extraction.md#3-the-bring-any-chart-pipeline-plotsona), C02-T12

## Context and phase

Area charts gave one value, or values half as high as they are (F-242). The coordinator accepted the design: read areas that stand on the zero line, and refuse those that lie on each other with a warning.

## What was done

- `raster::areas`: a colour's shape, its edge, its ends, bands of a stack, outlines, and lines that show through a pale fill.
- A bar's ends must be level (`raster::marks::bars`).
- `SNR-ENG-332` for areas that lie on each other. Reading them is C02-T12 in the plan.
- The accuracy harness compares curves on a number axis at the known x values and holds area charts to the C02 bar. Three area charts joined the corpus.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| Steep areas missed the bar | A mean over 4 columns cuts the tips off | A steep window gives its turning point |
| The half transparent chart had a second series | The axis line shows through the fill | A straight line whose colour is the fill's, darker by the same amount in every channel, is no series |
| An area that is mostly level read at half its height | The first rule asked for a drifting edge | The rule asks where the high columns stand |
| Two new charts missed the vector reader's bar | Up to a pixel between Vega's axes and marks (F-356) | The drawings are in a folder of their own; the vector reader is unchanged |

## Verification

On Windows, after the touch step for the shared build folder:

- PLOTSONA: 163 tests pass, 3 are ignored as before. No snapshot moved. The app core, the CLI and i18n: 582 pass, 3 ignored.
- Clippy with `-D warnings` on these four crates, `cargo doc` with `-D warnings` on PLOTSONA, `cargo xtask codegen` (only `SNR-ENG-332` is new in the error codes).
- Accuracy: 60 rows for lines and bars are unchanged, 16 clean area renders are within the bar (F-355).
- Not run: the whole workspace, the WebAssembly check, the fuzz targets, the Python package, the real app. No screen reader and no listening.

## Next steps

- [ ] C02-T12: stacked areas.
- [ ] A line that runs along zero over at least 80 % of its pixels is read as a histogram, as before this change.
- [ ] Try an area chart in the real app: the calibration dialog, then the Points tab.
