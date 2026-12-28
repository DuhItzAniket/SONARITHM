# 2026-12-28: When the rows of an audification sound (C05-T13)

> **Date(s):** 2026-12-28. **Phase:** C05. **Author:** CURVASONA session, written by an AI agent, not yet reviewed.
> **Related:** [RFC-0009 §5, amendment note](../../rfcs/0009-echometric-insights-in-the-score.md), [F-265](../../research-paper/findings-log.md)

## Context and phase

- An insight of an audification had no marker, or one at the wrong moment, unless the audification played a whole table in time order. Local branch `audify-markers`, from `batch/next` (becfb2c1); not for v0.4.0.

## What was done

- `sonarithm_data::play_positions`: the rows that an audification plays and where each sounds, by the encoder's own rule.
- The compiler times the markers with it. The `Audify` event is no longer asked for rows that it does not name.
- Tests with one spike in a series compare the marker with where the encoder put the spike: gaps, wrong order, uneven rows, all three together. The alarm of F-265 sounds on a filtered audification.

## Decisions

| Decision | Why | Record |
|---|---|---|
| No new field in the Score | the compiler still has the data and the filter when it makes the markers; row numbers would multiply the size of such Scores | RFC-0009 amendment note |
| Places are counted in samples and set to the whole sample for even rows | Scores that were right stay the same to the bit | `play_positions` |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| Uneven rows were marked wrongly too, which nobody had noticed | the encoder uses an even grid over time, the markers counted rows | the same rule; added to the RFC |

## Checks (Windows, 2026-12-28)

- Rust tests: 665 (data, compiler, facade, ECHOMETRIC, CURVASONA, SONOTRACE, CLI) and 440 of the app's core; none failed. Clippy, rustdoc and the dependency rules are clean.
- No golden case (57), replication file (129) or snapshot moved.
- With the old `markers.rs` four tests fail: no marker with a gap, the marker at sample 10 for a spike at 49 in rows stored backwards, at sample 50 for a spike at 56 in uneven rows, and no alarm for F-265. The test for even rows passes with both.
- Not checked: the desktop app itself, listening, Linux and macOS.

## Next steps

- [ ] The known issue of v0.4.0 about filtered audifications goes when this is released.
