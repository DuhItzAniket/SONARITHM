# 2026-12-28: The broader Erie importer

> **Date(s):** 2026-12-27–2026-12-28. **Phase:** C05-T10. **Author:** PLOTSONA session, written by an AI agent, not yet reviewed.
> **Related:** [04 §9](../../architecture/04-sonification-spec.md#9-importers), [the fixtures](../../../crates/engines/sonarithm-numisona/tests/erie/README.md), F-081, F-350

## Context and phase

A06's importer took the subset of Erie that maps onto spec v0.1 line by line. What needed a look at the data, such as `repeat`, was reported and left out. The task was to import more of it, from Erie's documentation only.

## What was done

- **Repeats** become one spec or one track per value, also over several fields and over the names of a `fold`.
- **Intervals** (`time2`, and a binned time) become durations.
- **Shorthands** in channels (`bin`, `aggregate`, named ticks, times in beats) are written out first, so the rest of the importer reads one form.
- **Scales, bins, aggregates:** see F-350 for the list.
- **The report** says two more things: a pitch range that was cut to 20 to 20,000 Hz, which it had kept quiet about since A06, and a channel whose field no imported transform makes, where a compile would stop.
- The importer's one file of 1,900 lines is now five.
- Seven fixtures, 15 new unit tests. One of them puts odd values in the place of every value of six fixtures.

## Decisions

| Decision | Why | Record |
|---|---|---|
| No computed values are written as data | they would lose their provenance | 04 §9 |
| No file is opened while importing | the import stays a pure function of its text; the report says what to write instead | 04 §9 |
| Where the documentation is silent, one reading and an entry in the report | the code would answer, but may not be read | F-350 |
| The imported specs stay at version 0.1 | nothing in them needs more | no ADR needed |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| The parts of a repeat could not be compared | each scale spans its own rows | the span of all parts is written as the domain |
| Rounded bins could have looped without end near 10^17 | adding 1 to such a number changes nothing | the edges are counted; a test covers it |

## Checks

- NUMISONA, with every crate built from this worktree: 114 tests, clippy and the docs build pass.
- `cargo xtask replication` passes; only `frequency`, `interval` and `manifests.json` changed.
- Not run: the rest of the workspace, other systems, and nobody has listened.

## Findings to log

- F-350: what the importer reaches now, and what each missing construct would take.

## Next steps

- [x] The replication gallery: two of its eight Erie examples are imported better. `frequency` is three specs, and `interval` has its durations; `manifests.json` and the READMEs follow. No other render changed.
- [ ] Join after v0.4.0.
- [ ] With the join, a line for the changelog, whose open section is v0.4.0's until then: "Erie import takes over much more: repeats, intervals, bins and aggregates inside channels, scale types, standard deviations, times in beats and tick intervals. The report names what is still left out."
- [x] A fuzz target for the importer (`erie_import`), which A06 had planned and never got. Ten minutes on Windows: 300,423 inputs, no crash, no hang, and every imported spec had the shape of a SONARITHM spec. The nightly and the pull-request jobs find it by themselves.
- [ ] Somebody listens to the new fixtures.
