# 2026-12-27: The way to an audification in the app (C03)

> **Date(s):** 2026-12-27. **Phase:** C03, B05. **Author:** CURVASONA session, written by an AI agent, not yet reviewed.
> **Related:** [F-324, F-258, F-291](../../research-paper/findings-log.md), [keyboard and navigation §5.8 and §5.15](../../design/keyboard-and-navigation.md), [09 §3](../../architecture/09-desktop-app.md)

## Context and phase

- B05 could not hear ten years of hourly data in the real app. The coordinator asked what "Make the sound" does with it, and approved the repairs. Local branch `audify-reachable`, from `batch/next` (595f6730).

## What was done

- "Make an audification" in the calculator, one undoable edit that is compiled. Apply k compiles too.
- The message for a sound of more than 6 hours, with what can be done at each place.
- The mark "Audification" removes the channels it cannot take; another mark removes the speed-up.
- No false warnings about ticks and the reference tone.
- The mock host refuses 6 hours of notes and wrong channels, as the app core does, and knows `hours.csv`.

## Decisions

| Decision | Why | Record |
|---|---|---|
| The message has no advice; each place adds its own | "Choose what to hear" has no pace to change, the spec editor has | F-324 |
| Apply compiles, unlike the Inspector's other controls | "Apply" in the spec editor means that it is heard, and so does the sentence that was false | F-324, 09 §3 |
| The spec names no series and no time field | the app core then takes those of its calculator, so the readout and the sound agree | `audifySpec` |
| Focus goes to Play | the button has gone, as after "Make the sound" | KB-05 |

## Measurements

App core, the page's own requests, 87,672 rows, HW-01, before the repair (a084450a):

| Step | Release | Debug |
|---|---|---|
| Open the file | 52 ms | 709 ms |
| The calculator | 5 ms | 32 ms |
| "Make the sound", refused | 51 ms | 249 ms |
| Compile the audification | 53 ms | 236 ms |
| Start to play | 350 ms | 1,151 ms |

## Next steps

- [ ] B05: the walk from the file to the sound in the real app, by keyboard.
- [ ] The Inspector's other controls, Undo and Redo still do not compile, and nothing says so (F-291).
