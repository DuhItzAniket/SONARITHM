# 2026-12-28: A line at zero is a line

> **Date(s):** 2026-12-28. **Phase:** C02 (C02-T04), after v0.4.0. **Author:** PLOTSONA session, written by an AI agent, not yet reviewed.
> **Related:** F-357, F-356, F-355, C02-T12

## Context and phase

While reading area charts was built (#519), a test showed that a line along zero was read as a histogram. The coordinator asked for the proof on v0.4.0, the finding and the repair.

## What was done

- `areas::curve_at_zero` tells such a line from bars, and `classify` asks it.
- A chart with such a line joined DS-007's raster part.
- F-356 is closed: the vector reader is left as it is. Its cause was measured again and corrected.
- C02-T12 says that single areas were measured on Vega-Lite drawings only.

## Verification

On Windows, after the touch step for the shared build folder:

- The first test and the corpus chart fail with the reader of v0.4.0 and with that of the join, and pass with the repair.
- PLOTSONA: 165 tests pass, 3 are ignored as before. The app core and the CLI: 555 pass, 3 ignored.
- Clippy with `-D warnings` on PLOTSONA and the app core, `cargo doc` with `-D warnings` on PLOTSONA.
- Accuracy: 100 other rows unchanged, 10 new ones (F-357).
- Not run: the whole workspace, the WebAssembly check, the fuzz targets, the Python package, the real app.

## Next steps

- [ ] C02-T12.
