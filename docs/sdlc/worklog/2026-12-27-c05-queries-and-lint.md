# 2026-12-27: Queries on the command line, and experimental lint rules

> **Date(s):** 2026-12-27. **Phase:** C05 (T06, T08). **Author:** ECHOMETRIC session (queries and lint), written by an AI agent, not yet reviewed.
> **Related:** [ADR-0032](../../decisions/0032-the-lint-pass.md), [keyboard §7](../../design/keyboard-and-navigation.md), [11 §2](../../architecture/11-bindings-cli-plugins.md)

## What was done

- **C05-T06, the rest:** `sonarithm query`. The app core's code that collected a series' values and decided whether a mode or a sum means anything moved into the facade and the compiler, so the app and the command line share one implementation. ECHOMETRIC gives the extremes with every row that holds them.

## Decisions

| Decision | Why | Record |
|---|---|---|
| The minimum, maximum and range are checked against the navigation tree, not taken away from it | the menu's "maximum" and the explorer's key must land on the same point; a test compares both for every gallery series | no ADR needed: the proposal agreed on 2026-11-26 |
| "No value" exits with 0, an unknown series with 1 | "not meaningful" is an answer; a wrong name is a mistake | [11 §2](../../architecture/11-bindings-cli-plugins.md) |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| A field declared `ordinal` in the spec had no mode in the app | the app read only the data's own type | the spec's type wins, as 03 §3 says |
| Without an x field an answer said "at 3 of 1" | the total was written as 1 | the number of points |

## Checks

- 2026-12-28, Windows, C05-T06: 1,127 tests of the nine crates it touches passed and 3 were skipped; doctests, documentation, dependency rules and generated files are clean. Not run: the other crates, the desktop end-to-end tests, and a screen reader on the new command.

## Next steps

- [ ] C05-T08: SDR-39 and issue #500 (coordinator's answers)
- [ ] C05-T09: the suggester, after the coordinator's answer to the proposal
