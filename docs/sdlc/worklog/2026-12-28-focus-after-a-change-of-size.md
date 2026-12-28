# 2026-12-28: The focus after a change of size, in WebKit on Linux

> **Date(s):** 2026-12-28. **Phase:** B02-T06 (repair of F-249), v0.4.0. **Author:** PLOTSONA session, written by an AI agent, not yet reviewed.
> **Related:** F-352, F-353, [08 §5](../../architecture/08-interaction-and-accessibility.md#5-webview-accessibility-realities)

## Context and phase

A browser test failed in PR 558 in WebKit on Linux: after a change of the text size, the last button of Preferences had the focus and was out of view. Neither WebKit on Windows nor Chromium showed it.

## What was done

Three faults of the app, each with a test that fails without its repair:

| Fault | Repair |
|---|---|
| A control that had just got the focus was taken for one out of view | it counts as in view until the observer has told of it (b77c3f15) |
| The control came back one frame after the change | it is put back before that frame is drawn (989eddec) |
| When WebKit drew a frame between the focus and its own scroll, the control was given up for good | what the observer says counts only once the control has been in view (727634bd) |

The failure of these tests now says where everything is, and whether the control comes back later.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| Five guesses were wrong: content that arrives late, a cold start, a busy machine, an old scroll position, late fonts | each fitted what was known, which was only "out of view" | a failure message with the whole picture; it showed the third fault at its first catch |
| Traces never caught the third fault | the notes changed the timing | untraced repeats |
| Repeats on one machine missed it | it met the first tests on a new machine | many short jobs, each on a new machine |

## Checks

- Linux, WebKit, two rounds of 35 new machines: see F-353. The second round is green throughout.
- Windows, Chromium and WebKit: nine browser test files, 256 tests each, before the last commit, which only changes how long the tests wait.
- Not run: Firefox, the real app, a person with voice control.

## Next steps

- [ ] Try it in the real app: Preferences open, focus on "Close window", then change the text size in the system.
