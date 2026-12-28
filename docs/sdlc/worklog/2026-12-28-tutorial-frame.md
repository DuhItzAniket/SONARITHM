# 2026-12-28: The tutorial's frame and the quiet first start (B07-T01 part 2)

> **Date(s):** 2026-12-28. **Phase:** B07. **Author:** C05-T05 session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0017 "The tutorial"](../../decisions/0017-ipc-protocol-v1.md#the-tutorial), HS-03, HS-06, [F-374](../../research-paper/findings-log.md)

## Context and phase

Part 1 gave the UI texts that wait for the sound. This part gives the tutorial its place in the app, and three of its seven steps: a comfortable level, start and stop, and your own data. Practice with feedback, the part with evidence behind it, is part 4.

## What was done

- **The app core** opens the tutorial's project and marks it as not the person's work. The file with the 12 temperatures and its spec are in `crates/sonarithm-app/tutorial/`; the sound goes through the compiler like any other.
- **The UI** offers the tutorial in the Project region, has a Tutorial tab and four commands, and goes on with the step after an interruption.
- **Louder and Softer** are commands, 2 dB at a time. They are in the palette and in the first step. The approved wording also names a transport menu; the app has none, so they are not in one.
- **The first start** is at −20 dB, stored at once, and the first sound is followed by how to make it louder. Lost settings start at −20 dB too (F-374).

- **Not as approved, and to be decided:** the first step plays the tutorial's data, not HS-03's reference tone.

## Checks

On Windows, on `batch/next` at 6e01a012, with the source files touched first:

- `sonarithm-app` and `sonarithm-i18n`: 495 tests passed, 3 skipped. The desktop host: 33 passed.
- Clippy, `cargo doc` without warnings, `check-deps`, `cargo fmt`; the types were generated with `cargo xtask codegen`.
- Type check, ESLint, Prettier, Stylelint and the unit tests of `packages/ipc`, `packages/i18n`, `packages/ui` and the desktop app.
- All 607 browser tests in Chromium, 8 of them for the tutorial.
- **Not run:** WebKit, Firefox, the other crates' tests, the real app, a screen reader. Nobody has listened to the −20 dB.

Four older tests expected 0 dB after lost settings. They now expect −20 dB, as approved.

## For the CHANGELOG

- Added: a tutorial that teaches how to hear a chart, in the Project region and the Tutorial tab. Its first three steps are there.
- Added: "Louder" and "Softer" in the command palette.
- Changed: a new installation starts at a volume of −20 dB instead of 0 dB. A volume that is stored does not change.

## Next steps

- [ ] The owner listens to the −20 dB before any release has it.
- [ ] With NVDA: whether a step's text and its heading, which takes the focus, are heard twice.
- [ ] When the tutorial ships, the known issues say that its offer does not help someone who cannot see and has no screen reader.
- [ ] Parts 3 and 4: the explorer, and practice with feedback.
