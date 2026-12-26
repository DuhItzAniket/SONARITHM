# 2026-12-26: Live sound left rows out after a delay (C05, B06-T07)

> **Date(s):** 2026-12-26. **Phase:** C05, B06. **Author:** ECHOMETRIC session, written by an AI agent, not yet reviewed.
> **Related:** [F-313](../../research-paper/findings-log.md), [ADR-0017 "Listen live"](../../decisions/0017-ipc-protocol-v1.md)

## Context and phase

- Two live tests failed in #546 on the macOS runner. Branch `live-tests-macos`, from 56bde310.
- Both had the same cause, which was a fault of the app and not of the tests: a playhead more than 4 s behind jumped ahead over rows that had not been heard.

## What was done

- The playhead passes over silence only, and plays faster or slower for a while to stay near the newest data.
- A window that the engine refuses is tried again.
- Rows from before a sensor's restart are kept until the playhead has passed them, also while it catches up, and only the newest ones.
- The tests read what the engine has played from the control thread, so they do not depend on the machine's speed. New ones have bursts of rows, a stall of the control thread and a stall of the output (`NullConfig::stall`, an addition).

## Decisions

| Decision | Why | Record |
|---|---|---|
| 1.5 times the speed to catch up, half to hold back | no row lost and none twice; the pitch stays. INFER | ADR-0017 |
| A silence of more than 0.25 s is passed over while behind | a row a minute would otherwise be a minute late | F-313 |

## Findings to log

- F-313, logged.

## Next steps

- [ ] Say it when rows have left the window before their turn: with the notice about values outside the range.
- [ ] A listening check of the two speeds (HP-11, HP-21).
