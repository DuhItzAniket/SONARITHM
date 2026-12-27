# 2026-12-27: Three tests that failed now and then in WebKit, and the faults behind them

> **Date(s):** 2026-12-27. **Phase:** B02. **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [F-295, F-297, F-298 and F-299](../../research-paper/findings-log.md), [page keys in the lists](2026-12-27-list-keys.md)

## Context and phase

Two browser tests failed once each in CI, only in WebKit: the menu in a small window (`list-keys.spec.ts`) and the keys in the help (`help.spec.ts`). Both stayed failed for the 5 s of the check, so more time would not have helped. Both came from faults in the app. While this was repaired, the PLOTSONA lane found a third: Ctrl+End after a click in the table (`table.spec.ts`), about one of ten runs in WebKit.

## What was done

- **A menu out of view (F-297).** The page had scrolled past the "File" button, and React Aria opened the menu beside it, partly above the window. A menu and a select now bring their button into view first.
- **The check of the same test** counted the page's box as a region that scrolls. It no longer does.
- **The focus on the wrong place after a dialog (F-298).** A timer of React Aria focused the Preferences dialog in the moment between the closing of the key recorder and the return of the focus. Our dialogs now take their focus at once, so that timer is never started.
- **The table scrolled away after Ctrl+End (F-295).** A mouse move while the rows load left a scroll of React Aria to the old cell in place. The jump now says that the keyboard is in use, and scrolls to its cell once more in the next frame.

## Numbers

Playwright's WebKit on Windows, one worker. "One core" means that the test, the server and the browser shared one logical processor.

| Test | Where | Without the repair | With it |
|---|---|---|---|
| The menu in a small window | no load | 8 of 20 failed | 0 of 60 |
| The same | one core | not run | 0 of 40 |
| The keys in the help | no load | 0 of 20 | 0 of 40 |
| The same | one core | 14 of 40, all at the line that failed in CI | 0 of 40 |
| Ctrl+End after a click, 3,000 rows | no load | 23 of 240 in the traced runs; 3 of 40 in the PLOTSONA lane | 0 of 100 |

## Checks

- Five new tests (`f_297_*`, `f_298_*`, `f_295_ctrl_end_stays_in_view_if_the_mouse_moves_*`) fail without the repairs and pass with them, in Chromium and WebKit. The one for F-298 holds back the frames and lets the timers end, so it does not depend on the speed of the machine; the ones for the table make the mouse move themselves.
- With the first two repairs, the whole browser suite, one worker: 452 tests pass in Chromium and 449 in WebKit (3 are skipped there). After the repair of the table, the table, find, cursor, points, list and help tests again: 106 pass in each. Firefox was not run.
- 371 unit tests, the 76 stories in four themes, types, lint and formatting pass.

## Problems and dead ends

- For the menu, a late scroll of the browser was suspected first. A trace of every scroll showed that none was undone.
- For the table, a first repair passed 100 of 100 runs and did not do what it said: the trace showed that React Aria still scrolled. Its test passed without it too. The number of green runs had proved nothing about the cause.
- For the focus, the timer was suspected early and wrongly ruled out: after a normal key press it is cancelled within 2 ms. It stays only if the last focus came from no key and no mouse, as the test's own `focus()` does.

## Next steps

- [ ] F-299: the focus is lost when the window becomes narrow (`Frame.tsx`).
- [ ] The real app and a screen reader.
