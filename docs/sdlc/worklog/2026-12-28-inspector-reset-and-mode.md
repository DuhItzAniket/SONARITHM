# 2026-12-28: Two edits in the Inspector that lost the sound

> **Date(s):** 2026-12-28. **Phase:** B05 (B05-T02, B05-T06; for v0.4.0). **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [F-340 and F-341](../../research-paper/findings-log.md), [keyboard §5.8](../../design/keyboard-and-navigation.md#58-inspector)

## Context and phase

Both faults were found by reading, for the profiles (B05-T10) and for the design of the music settings (C04-T09). The coordinator asked for both repairs in v0.4.0, without anything of the profiles.

## What was done

- **F-340:** a default rate or reference tone is named as a default, and a changed one can be reset. Before, the reset left an empty object that does not compile.
- **F-341:** another mode than Presentation takes the musical settings away in the same edit, and the app says so. Undo brings both back. This holds for the switch, its reset and the palette.
- **Mock host:** it reports the two defaults at the app core's pointers, and refuses an empty pace, an empty reference tone and `music` outside Presentation. It had accepted all three, so no test could see the faults.

## Checks

- Each new test of the page fails without its repair, in the unit tests, in Chromium and in WebKit. The two Rust tests show what the app core refuses, so that the mock host stays true to it.
- `sonarithm-app` and `sonarithm-i18n`: 480 tests pass, 3 are ignored; clippy, format and the docs build are clean.
- The tests of the Inspector, the mode, "Choose what to hear", the audification, the spec editor and the palette pass in Chromium and WebKit (58 each), on Windows with the mock host. 293 unit tests of the desktop app and 13 of `packages/i18n` pass.
- **Not run:** Firefox, the other browser tests, the real app, a screen reader.

## Next steps

- [ ] In the real app: change the rate, reset it, and hear the sound go on.
