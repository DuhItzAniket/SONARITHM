# 2026-12-28: Keys typed as a dialog opens

> **Date(s):** 2026-12-28. **Phase:** B02 (B02-T07, B06-T06; for v0.4.0). **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [F-342](../../research-paper/findings-log.md), [keyboard §2](../../design/keyboard-and-navigation.md), [F-298's worklog](2026-12-27-webkit-repairs.md)

## Context and phase

A test in PR 565 failed twice in WebKit on Linux: the command palette was open, and its field was empty although the test had typed "Undo" and Enter. The coordinator asked for a helper that waits, and whether the same happens to a person who types at once. It does, after a press by a screen reader.

## What was done

- **All dialogs:** the field in which a dialog starts has the focus as soon as the dialog opens (`FocusAtOnce` in `packages/ui`).
- **"Connect to a live stream…":** the question takes the focus back to Cancel only if it was lost. The first repair made this fault visible: two of its tests failed in Chromium and one in WebKit.
- **Tests:** `e2e/command-palette.ts` opens the palette and waits for its field; 27 test files use it. `e2e/frames.ts` holds back the frames.

## Checks

- On Linux in WebKit, the test of PR 565 unchanged: 33 of 40 runs failed without the repair, 0 of 40 with it. This was a temporary workflow on a branch that is deleted.
- On Windows in Chromium and WebKit: each repair taken out makes its own `f_342_*` tests fail. The one with Space passes either way and stays as a guard. With both, the tests of the palette's focus and of the live streams pass (16 in each browser).
- With the first repair alone, the tests of help, dialogs, palette, audification and streams: 119 of 121 pass in Chromium and 120 of 121 in WebKit; the others are the fault in the live stream dialog.
- **Not run:** Firefox, the real app, a screen reader. The whole browser suite was still running when this was written.

## Next steps

- [ ] In the real app with NVDA: press a button in browse mode, then the palette's shortcut, and type at once.
