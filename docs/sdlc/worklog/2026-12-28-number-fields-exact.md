# 2026-12-28: Number fields keep what is typed

> **Date(s):** 2026-12-28. **Phase:** C02-T10, C02-T11 (screens of v0.4.0). **Author:** PLOTSONA session, written by an AI agent, not yet reviewed.
> **Related:** F-351, [keyboard §5](../../design/keyboard-and-navigation.md)

## Context and phase

The CURVASONA session found that React Aria's number field rounds to three decimals and writes the rounded number back. The coordinator asked for one repair for all fields before v0.4.0.

## What was done

- Our `NumberField` shows every digit, so what it writes back is the number that was typed. It is one change in `packages/ui`; the uses only lost their own settings.
- An exponent can be typed.
- The app says and shows small numbers as they are (`number-text.ts`).
- `UnitNumberField` (the Inspector) no longer adds noise when a prefix is converted.

## Every use, checked

| Field | Before | Now |
|---|---|---|
| Value of an anchor; corrected and added point; Find a value, Go to x | three decimals | exact |
| Speed-up k | three decimals, by choice | exact; 0.001 to 10 billion as before |
| Listen live, lowest and highest value | twelve decimals | exact |
| New function (values of names, from, to, step) | three decimals, then 15 digits and no exponent (F-325) | exact |
| Pixel x and y, Go to row, latency, braille cells | whole numbers by their step | the same |
| Inspector: ranges, pace | kept, but shown as 0 when small | kept and shown |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| `1e-5` became 15 | React Aria's check for each key knows no exponent, though its parser does | the check is widened in one place; a story fails if an upgrade changes it |

## Checks

- The new tests fail with the old field (three stories, three browser tests) and pass with the new one.
- 79 stories pass with axe in each of the four themes. The affected browser tests pass in Chromium (212) and WebKit (210), on Windows with the mock host. Not run: Firefox, the other browser tests, the real app, a screen reader.
- After everything of the night was joined, and with the exponent in "New function…": the function, points, calibration, find, number-fields, audify, focus-in-view, inspector and listen tests pass in Chromium and WebKit (157 each).
- 290 unit tests of the desktop app, 57 of `packages/ui` and 13 of `packages/i18n` pass.

## Next steps

- [ ] The data table shows six decimals, so a value under 0.0000005 reads as 0 there. Not changed here.
- [ ] A try in the real app, with NVDA.
