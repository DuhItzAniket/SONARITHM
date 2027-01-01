# 2027-01-01: Every value in the table (B04-T09 part 2)

> **Date(s):** 2027-01-01. **Phase:** B04. **Author:** C05-T05 session, written by an AI agent, not yet reviewed.
> **Related:** [F-330, F-376](../../research-paper/findings-log.md), [ADR-0017 §6](../../decisions/0017-ipc-protocol-v1.md#6-binary-views), [03 §7](../../architecture/03-data-model.md)

## Context and phase

In the probe of part 1, a search for "no value" found 66 cells, and 18 of them have none. This part repairs the table, its search and the plot.

## What was done

- **A cell is empty only where its row has no value.** Every type of column has a text, or a name for what it is.
- **Two column types in the binary views,** with header version 3: numbers as text, for what neither a float nor a signed integer holds exactly, and values that are not shown. Core and UI changed in one commit, and both refuse an unknown version, type or kind instead of showing an empty cell.
- **Numbers keep their digits:** "1,234.50" stays so, and 18,446,744,073,709,551,615 is not rounded. Where a browser cannot format such a text, it is shown as it is.
- **The search** compares such numbers in every digit: 1234.5 finds 1,234.50. "no value" finds rows without a value only.
- **The plot** reads decimals through a float. The cursor finds its place on dates with more than four digits, and a date before the year 1 has its "BC", which was missing.
- **The calendar function** moved from `sonarithm-i18n` to `sonarithm-core`, because the data layer needs it, too.
- **F-376** (NaN from Parquet and Arrow files) is written down and left open: the repair belongs into the reader.

## Checks

On Windows, on f297849a, with the sources touched first:

- **Rust:** `sonarithm-core`, `-i18n`, `-data`, `-compiler`, `-audaxis`, `-echometric`, `sonarithm` and `-app`: 1272 of 1273 passed; the one failure was a test that took header version 3 for a newer one. With it repaired, `-core`, `-i18n`, `-data` and `-app` ran again: 855 passed, 4 skipped; `sonarithm-desktop` 33 passed. Clippy, `cargo doc`, `check-deps`, `wasm-check`, `fmt` and codegen are clean.
- **UI:** type check, lint and unit tests pass (ipc 16, i18n 13, ui 58, desktop 349).
- **Browser:** the tests of the table, its search, the plot, the cursor, the playhead, the points and the tutorial pass in Chromium and WebKit (244). WebKit writes a decimal of 22 digits with all of them.
- **The texts of the largest and smallest time stamps** agree with a separate calculation in Python.
- **Not run:** the other browser tests, Firefox, the search's benchmark, files from other programs, the real app and a screen reader.

## For the CHANGELOG

- Written there.

## Next steps

- [ ] Part 3: lengths of time and infinite values in speech.
- [ ] With NVDA: how "-010000-01-01" and "list, not shown" are read.
