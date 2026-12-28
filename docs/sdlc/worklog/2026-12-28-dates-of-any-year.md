# 2026-12-28: Dates of any year, and no silence (B04-T09 part 1)

> **Date(s):** 2026-12-28 and 29. **Phase:** B04. **Author:** C05-T05 session, written by an AI agent, not yet reviewed.
> **Related:** [F-330](../../research-paper/findings-log.md), [keyboard §6](../../design/keyboard-and-navigation.md)

## Context and phase

F-330 found that a date after the year 9999 stops the sound or the speech. A probe with one Parquet file showed that more kinds of values are called missing, so the task has three parts now. This is the first one, for itself, because it also repairs a fault of C05-T05: one such date replaced the whole text of `describe`.

## What was done

- **One function writes a day:** `Localizer::day` takes the days since 1970, and AUDAXIS and ECHOMETRIC both use it. Up to the years ±999,999 ICU writes the date. Beyond, ICU would silently give its last date, so that is checked, and the year is written apart: "July 11, year 5,881,580".
- **The year in short announcements** outside the years -9999 to 9999 (INFER): it is what is odd about such a date.
- **No silence:** every place that dropped the composer's error now says that there is no text: moves, "where am I", answers, the table's cursor, the pause, the braille line, the list of insights and live alarms.
- **Descriptions:** a line that cannot be made says so in its place, and the others stay.

## Checks

On Windows, on e18db705, with the sources touched first:

- **Rust:** `sonarithm-i18n`, `-audaxis`, `-echometric`, `sonarithm` and `-app` 933 passed, 5 skipped; `sonarithm-desktop` 33 passed. After a last change to the braille line, its tests and the new ones were run again. `cargo doc`, `check-deps`, `wasm-check`, `fmt` and codegen are clean.
- **Clippy** is clean but for one finding that the base already has: `Request::name` in `ipc.rs` is one line too long.
- **UI:** type check, and the unit tests of i18n (13), ipc (16) and desktop (346).
- **What the tests found:** ICU's day number panics in a debug build near the largest 64-bit days, so the year is checked first.
- **Not run:** browser tests (no UI code changed), other crates, the real app, a screen reader. The text for a live alarm that cannot be made has no test of its own: nothing is known that makes one fail.

## For the CHANGELOG

- Written there.

## Next steps

- [ ] Part 2: the table, its search, the binary pages and the plot.
- [ ] Part 3: lengths of time and infinite values in speech.
- [ ] With NVDA: how "Jul 11, year 5,881,580" sounds.
