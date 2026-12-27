# 2026-12-27: Find in the table

> **Date(s):** 2026-12-27. **Phase:** B04, B03. **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0017 "Finding a cell"](../../decisions/0017-ipc-protocol-v1.md#finding-a-cell), [keyboard §5.18](../../design/keyboard-and-navigation.md), [the work before it](2026-12-27-help-and-find.md)

## Context and phase

Primary+F in the Table tab said that it could not search. The UI holds 1,000 rows at a time, so the search is a new command of the app core. The coordinator approved the protocol text before it was written.

## What was done

- `sonarithm-data::find`: the next or previous cell that matches, in the order of a page, and how many match. The order of a page and of a search is one function now.
- `table_find` in the protocol, with a limit on the text and one search at a time. The host searches outside its lock on the app core and on a thread for blocking work.
- The dialog "Find in the table", F3 and Shift+F3 (macOS also Cmd+G and Shift+Cmd+G).
- A page of a duration column no longer converts the whole column again for each cell.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| A match in a column out of view gave the focus to its row, not to the cell, and Primary+End did the same | React Aria renders only the columns in view of the grid, and the element around the grid scrolled | the grid itself scrolls (`table.module.css`), for every table |
| A search that answered after a sort went to the wrong cell | its answer is a place in the order it was asked for | a sort, or other data, drops the search |
| A search from the dialog made a running F3 say that the table could not be searched | the newer search ends the older one | the dialog drops the search by F3 |
| A Greek word in capitals was not found by its start | the capital sigma has another small letter at the end of a word | both count as one |

## Decisions

- A newer search ends an older one, instead of being refused while that runs: after Escape on a slow search the next one starts at once.

## Checks

- The Rust was formatted and read by reviewers; when this was written it had **not been compiled**, and no Rust test had run.
- The first checks of the UI ran with a local stand-in for the generated types. With the real ones (3765b91d), the type check, the unit tests and the browser tests of `table-find`, find, table, points and help were run again in Chromium and WebKit and pass. One table test failed once in Chromium: it did not expect "Speech off" in one text with the palette's count, which the announcer does when both come at once. The test now allows it.
- Browser tests in Chromium and WebKit: `table-find`, find, table, points, help, palette and cursor, and function in Chromium. All passed. The full run and Firefox have not been run. The 76 component stories pass with axe in each of the four themes, the table with 1,000 rows among them.
- 278 unit tests of the desktop app and those of the four packages, types, lint and formatting pass; axe finds nothing in the dialog.
- No screen reader was tried, and not the real app.

## Build and measurement (AXONOTE lane, same day)

- The Rust compiled as written. Clippy asked for one annotation in the tests. The protocol types and two error codes were generated.
- On Windows: 703 tests of `sonarithm-data`, `-app`, `-i18n` and the desktop host, their doctests, clippy, types, lint and 278 frontend tests pass with the generated types.
- A search over 1M rows × 5 columns takes about 0.27 s, and 0.28 s in a sorted table ([benchmarks log](../../research-paper/benchmarks-log.md)). The app core is free meanwhile.

## Page keys in the table (F-295)

- The PLOTSONA lane found that Page Down left the focused cell out of view. The causes and the fix are in [F-295](../../research-paper/findings-log.md): the browser scrolled as well, the header covered a row, and the first row's key, 0, counted as no row.
- Four new tests, which fail without the fix. Three press the keys one after another, wait for a late scroll and check that the cell is between the header and the edge: 600 and 3,000 rows, and a Mac's platform. One checks that moving along the headers does not scroll the rows.

## Next steps

- [x] The same page keys in React Aria's lists, and Cmd+Home in the points table on a Mac (F-295): [worklog](2026-12-27-list-keys.md).

- [x] `cargo xtask codegen`, the build and the Rust tests: see above.
- [x] `cargo bench -p sonarithm-data --bench find_cell`: see above.
- [x] B05: the search and the page keys in the real app on Windows (462ce430): 35 checks pass.
- [ ] Hear it with a screen reader: whether the old cell is read before the found one, and whether F3 reaches the app.
- [ ] Searching the points.
