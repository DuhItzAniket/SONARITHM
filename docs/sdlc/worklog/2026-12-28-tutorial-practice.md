# 2026-12-28: Practice with feedback in the tutorial (B07-T01 part 4)

> **Date(s):** 2026-12-28. **Phase:** B07. **Author:** C05-T05 session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0017 "The tutorial"](../../decisions/0017-ipc-protocol-v1.md#the-tutorial), SDR-37, HS-03

## Context and phase

Part 2 gave the tutorial its frame. This part adds its heart, steps 3 and 4: the person answers first and then learns what it was. That is the only kind of training that the study behind SDR-37 supports.

## What was done

- **Step 3, "High is more":** where is it warmest, at the start, in the middle or at the end?
- **Step 4, "Read a value":** about how many degrees is it in one month? Five rounds, then as many more as wanted. Five is INFER; the study had 22 trials.
- **Every round has data that nobody has heard,** made by the app core from a seed. Step 3 has it too, not the year of steps 1 and 2: everybody knows that a year is warmest in the middle.
- **Reading an answer:** "21,5", "21.5" and "21 degrees" count. Two numbers, another unit or a word are asked again, without a remark. The words that may stand beside the number are in `tutorial.ftl`, so a translation has its own.
- **Feedback is two facts:** "It was 21 degrees. You said 18." The same answer is said to be the same. Nothing is counted, praised or stored.
- **After the feedback nothing goes on by itself.** The same data can be played again.
- **Without hearing:** every sound of the tutorial has a line of text, and every step has Skip. In the steps of practice the line is behind a button, because it answers step 3.

## Checks

On Windows, on 7d946254, with the sources touched first:

- **Rust:** `sonarithm-app` and `sonarithm-i18n` 500 passed, 3 skipped; `sonarithm-desktop` 33 passed. After that a test of the ends of the range was tightened, and the 11 tests about the tutorial and clippy for `sonarithm-app` were run again. Clippy, `cargo doc`, `check-deps`, `fmt` and codegen are clean.
- **Rounds:** ten in a row from six first seeds do not resemble each other. A round with 0 and 30 is read as "0 degrees C. 1" and "30 degrees C. 5", and nothing calls these values clamped or outside.
- **UI:** type check, lint and unit tests pass (ipc 16, i18n 13, ui 57, desktop 317).
- **Browser:** the 11 tests of the tutorial pass in Chromium and in WebKit, three times each. 251 Chromium tests of the project, files, settings, palette, table, explorer, dialogs, keys, help, frame and announcer pass.
- **Not run:** the rest of the Chromium tests, Firefox, other crates, the real app and a screen reader. Nobody has listened to a round.

## For the CHANGELOG

- Added: the tutorial has practice with feedback: answer what you heard, and learn what it was.

## Next steps

- [ ] With NVDA: whether the question, the field and the feedback are heard in a good order, and whether the first round is too long to listen to.
- [ ] A person who does not know the app tries the five rounds, and says whether that is enough.
- [ ] Part 3: the explorer (steps 5 and 6).
