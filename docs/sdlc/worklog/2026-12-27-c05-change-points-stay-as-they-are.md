# 2026-12-27: Change points stay as they are (C05)

> **Date(s):** 2026-12-27. **Phase:** C05. **Author:** ECHOMETRIC session, written by an AI agent, not yet reviewed.
> **Related:** [F-264, F-318, F-322](../../research-paper/findings-log.md)

## Context and phase

- One spike gives two false change points (F-264). The condition for a repair was that it loses no step that PELT finds in exact data, and that a serious fault in the review ends the attempt.

## What was done

- Two repairs were built, measured and reviewed. Both lost real steps in exact data: the first in staircases, the second on ramps with a decimal slope. The detector, its snapshots and its texts are unchanged.

## Decisions

| Decision | Why | Record |
|---|---|---|
| PELT stays as it is | a lost step is worse than a known false one, which the notes name | F-322 |

## Lessons

- A test that compares with the present detector is only as good as its shapes. It had slopes of 0 and 1 a row, and the fault was at 1.1.

## Next steps

- [ ] A decision whether to try again: the small rounding repair is named in F-322.
