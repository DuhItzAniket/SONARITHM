# 2026-12-28: a short run with NVDA of what had failed that morning

> **Date(s):** 2026-12-28. **Phase:** B05, with parts of B06. **Author:** B05 UI session, written by an AI agent.
> **Related:** [worklog conventions](README.md), [the run before](2026-12-28-nvda-run-six-screens.md), [findings log](../../research-paper/findings-log.md) (F-306, F-308, F-309, F-237, F-390), [release checklist](../releases/v0.4.0.md)

## Goals

- Hear the repairs of F-306, F-308 and F-309 with NVDA.

**This is an agent's run. It does not replace a person listening, and HP-07 stays open.**

## Conditions

- NVDA 2026.3.3 on one Windows laptop, a debug build of 7734c84b, 12:32 to 12:38. A person clicked once, and no input came after that.
- 26 steps in 5.2 minutes, in two parts, with 247 lines of speech read as text. The driver sent the keys to the page only. The app played at -60 dB. NVDA ran with a copy of its settings and was closed afterwards.
- What such a run cannot say is in [the run before](2026-12-28-nvda-run-six-screens.md): above all, whether something was cut off.

## Results

26 of 28 checks passed. Both misses are the same fault, at the start of an export.

| Point | This morning (1df24a35) | Now (7734c84b) |
|---|---|---|
| The question before a live stream (F-306) | "Cancel button" | The question, what will be opened, that nothing is sent, then "Cancel button" |
| Close open data; New project with unsaved work (F-306) | Not in that run | The question and what is lost, then "Cancel button" |
| Characters before the result, first file opened (F-308) | 601 | 143 |
| Characters before the result, "Make the sound" (F-308) | 467 | 147 |
| Find in the table (F-309) | "12, row 28", where 13 was right | The right row, five of five |
| The chosen file of the export (F-309) | Nothing | "File: lev.wav" |
| "Make the sound" for the first time (F-309) | "This replaces the project's spec" | Not said |
| A refusal in "Choose what to hear" (F-309) | "alert ⚠︎", then the reason | "alert", then the reason |
| Mode in the Inspector (F-309) | The sentence three times | Once |
| The start of an export (F-309) | "Not started"; the second time "100%" | **The same** (F-390) |
| Enter on Play (F-309) | Nothing; whether it played was not recorded | Nothing. It played, and the button was called "Pause" |

### Heard beside it, all low

- As Find goes on, NVDA can first say an old cell as "unselected", once with a value that was not the match before (F-390).
- The questions are read twice, and one transport button is named before the right place after a dialog closes, as in F-237.

### Not checked

- The other questions of F-306: relink, recovered work, the data choice on Save, a chart image.
- The space in "days.csv 60 rows" was seen on the page and not read by NVDA. The result after Connect was not reached, because the question was answered with Escape.
- Everything that [the run before](2026-12-28-nvda-run-six-screens.md) left out.

## Next steps

- [ ] F-390 in the next batch.
- [ ] In a later run with NVDA: a button pressed in browse mode, then the palette's shortcut and typing at once (F-342).
- [ ] A person with NVDA (HP-07).
