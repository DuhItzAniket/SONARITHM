# 2026-12-28: Rows of a table that took no clicks after the clock was set back

> **Date(s):** 2026-12-28. **Phase:** B04 (B04-T05), v0.4.0. **Author:** PLOTSONA session, written by an AI agent, not yet reviewed.
> **Related:** F-354, F-309, [findings log](../../research-paper/findings-log.md)

## Context and phase

Find out why a cell of the table took no click in one run of PR 558 on Linux, and repair what can be repaired.

## What was done

- The test that failed now says what lies on top of a cell and what takes no pointer events.
- `DataTable` gives the rows their pointer events back one second after the last scroll, if React Aria has not, as after the clock was set back (F-354).

## Verification

On Windows, with the repair of F-309 in the same table:

- `f_354_rows_can_be_clicked_after_the_clock_was_set_back`: without the workaround 3 of 3 fail, with it 10 of 10 pass, in WebKit and in Chromium.
- `table.spec.ts`, `table-find.spec.ts` and `small-window.spec.ts`: 72 of 72 in WebKit, 72 of 72 in Chromium.
- A temporary test logged the pointer events and the order of the rows after a jump: the two repairs do not disturb each other.

## Open

- The reason of the failure on Linux is not known. A corrected clock is possible, and nothing shows it.
- A scroll of the page around the table is heeded but has no test: no window was found in which it scrolls far enough.
- Not tried in the real app. The fault is not reported to React Aria; that needs the owner's word.
