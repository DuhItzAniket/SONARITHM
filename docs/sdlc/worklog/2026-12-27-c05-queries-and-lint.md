# 2026-12-27: Queries on the command line, and experimental lint rules

> **Date(s):** 2026-12-27. **Phase:** C05 (T06, T08, T09; issue #500). **Author:** ECHOMETRIC session (queries and lint), written by an AI agent, not yet reviewed.
> **Related:** [ADR-0032](../../decisions/0032-the-lint-pass.md), [keyboard §7](../../design/keyboard-and-navigation.md), [11 §2](../../architecture/11-bindings-cli-plugins.md)

## What was done

- **C05-T06, the rest:** `sonarithm query`. The app core's code that collected a series' values and decided whether a mode or a sum means anything moved into the facade and the compiler, so the app and the command line share one implementation. ECHOMETRIC gives the extremes with every row that holds them.
- **C05-T08:** three experimental lint rules: more than 4 series at once (SDR-26), tones of two series within 1 ERB (SDR-28), and a session longer than 45 minutes (SDR-39).
- **Issue #500:** four AUDAXIS warnings are now the lint pass's; `SNR-ENG-105` stays.
- **C05-T09:** the mapping suggester in NUMISONA, with `sonarithm suggest`.

## Decisions

| Decision | Why | Record |
|---|---|---|
| The minimum, maximum and range are checked against the navigation tree, not taken away from it | the menu's "maximum" and the explorer's key must land on the same point; a test compares both for every gallery series | no ADR needed: the proposal agreed on 2026-11-26 |
| "No value" exits with 0, an unknown series with 1 | "not meaningful" is an answer; a wrong name is a mistake | [11 §2](../../architecture/11-bindings-cli-plugins.md) |
| SDR-39 reports only the length of a session, with two figures it does not judge | no threshold for comfort has been measured (F-016) | [ADR-0032](../../decisions/0032-the-lint-pass.md) amendment |
| An experimental rule that the spec does not name is silent, not reported as off | otherwise every spec would get three notes about rules nobody asked for | the same amendment |
| The suggester lives in NUMISONA | its rules and the concept table are there, and engines may not depend on each other | [07 NUMISONA](../../architecture/07-engines.md) |
| "Order by x", planned as a suggestion, was left out | the default already takes the field with the role x | the same section |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| A field declared `ordinal` in the spec had no mode in the app | the app read only the data's own type | the spec's type wins, as 03 §3 says |
| Without an x field an answer said "at 3 of 1" | the total was written as 1 | the number of points |
| A suggestion's sentence cited all its rules, also those of other sentences | one list of rules for every message | each sentence cites its own; a test compares them with the suggestion's list |
| The first list of notes that a followed suggestion may bring was incomplete: it named `SNR-LINT-002` and `SNR-ENG-004`, not `SNR-SPEC-080` | the test stopped at its first finding, and it compared codes only, so a second finding with a known code passed unseen | the test collects every finding and compares code, severity, message and count; each expected note is named with its reason and allowed only as information. The note about a default may come only with a spec's first track, or once per series when one track is split into several |
| `station_id` in a table written in the spec was offered as pitch | inline whole numbers are read as decimals (F-360) | open; not part of this task |

## Checks

- 2026-12-28, Windows, C05-T06: 1,127 tests of the nine crates it touches passed and 3 were skipped; doctests, documentation, dependency rules and generated files are clean. Not run: the other crates, the desktop end-to-end tests, and a screen reader on the new command.
- 2026-12-28, Windows, C05-T08: 736 tests of ECHOMETRIC, the facade, the app core and the CLI passed and 3 were skipped; the other checks as for T06. Not run: ECHOMETRIC's reference crate. No listener has judged the three rules.
- 2026-12-28, Windows, issue #500: 1,119 tests of the nine crates it touches passed and 3 were skipped, and no snapshot moved; the other checks as for T06.
- 2026-12-28, Windows, C05-T09, second round (twelve crates): 1,377 tests ran, 1,376 passed, 1 failed (the lint findings of a followed suggestion) and 3 were skipped. The golden audio is identical, and all 129 generated files of the replication match.
- 2026-12-28, Windows, C05-T09, third round (NUMISONA, the facade, the app core and the CLI): 686 tests ran, 685 passed, 1 failed (the same test, now with its whole list) and 3 were skipped; clippy over the workspace, doctests, documentation, dependency rules and generated files are clean.
- 2026-12-28, Windows, C05-T09, the third round again on the final commit: 687 tests ran, all passed, and 3 were skipped; the TypeScript catalogue tests pass and the other checks are clean as before. Not run: the Python tests, the desktop end-to-end tests, the WebAssembly check, and a screen reader on the new command.

## Next steps

- [ ] C05-T11: the IPC command and the panel for suggestions
