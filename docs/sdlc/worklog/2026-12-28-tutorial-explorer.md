# 2026-12-28: The chart explorer in the tutorial (B07-T01 part 3)

> **Date(s):** 2026-12-28. **Phase:** B07. **Author:** C05-T05 session, written by an AI agent, not yet reviewed.
> **Related:** [keyboard §4.2, §5.10](../../design/keyboard-and-navigation.md), [ADR-0017 "The tutorial"](../../decisions/0017-ipc-protocol-v1.md#the-tutorial)

## Context and phase

Parts 2 and 4 gave the tutorial its frame and its practice. This part adds steps 5 and 6, so all seven steps are there. It was built after part 4, because practice has the evidence (SDR-37) and the explorer has not.

## What was done

- **Step 5, "Move through the chart":** go to the chart explorer, down to one month, then on until there is nothing further.
- **Step 6, "Ask the chart":** go to the warmest month, ask "Where am I", go to month 3.
- **What comes next is said as soon as a part is done,** after the sound and the value, and the focus stays in the explorer. Nobody has to go back to the tab.
- **A part is done by what the app core replies** to the explorer's verbs, never by a key. A remapped key, the palette and the "Go to an x value" dialog count too. A move in the table does not: these steps are about the explorer.
- **No contract changed.** The reply to `nav_move` already names the outcome, the edge, the level and the row.
- **Arrow keys are named in words** ("Down arrow", "Ctrl+Up arrow").
- **The tab says how a screen reader lets the arrow keys through,** in the words of the help.
- **"Skip this step":** a test holds Enter, then Space, for 0.6 s; one step is skipped each time, and every new step is announced once.

## Checks

On Windows, on 7d946254, with the sources touched first:

- **Rust:** `sonarithm-app` and `sonarithm-i18n` 501 passed, 3 skipped; `sonarithm-desktop` 33 passed. Clippy, `cargo doc`, `check-deps`, `fmt` and codegen are clean. One new test holds the app core to the replies that the two steps wait for.
- **UI:** type check, lint and unit tests pass (i18n 13, desktop 319).
- **Browser:** the 13 tests of the tutorial pass in Chromium and in WebKit, twice each. Of the full Chromium run, in two halves, the first half passes (318 tests); the second is still to run.
- **Not run:** Firefox, other crates, the real app and a screen reader. That the instruction is heard after the value follows from the order in the app core's queue; nobody has heard it.

## For the CHANGELOG

- Added: the tutorial teaches the chart explorer: moving, its ends, the maximum, "Where am I" and going to a value.

## Next steps

- [ ] With NVDA: whether the next instruction is heard after the value, whether the explorer switches to focus mode as step 5 expects, and "Skip this step" with a held key.
- [ ] A person times the seven steps.
- [ ] Part 5: the real app, −20 dB by ear, and the known-issue text.
