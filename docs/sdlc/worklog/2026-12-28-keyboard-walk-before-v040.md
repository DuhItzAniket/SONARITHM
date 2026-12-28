# 2026-12-28: a keyboard walk in the real app before v0.4.0

> **Date(s):** 2026-12-28. **Phase:** B05, with parts of B02 and B06. **Author:** B05 UI session, written by an AI agent.
> **Related:** [worklog conventions](README.md), [findings log](../../research-paper/findings-log.md) (F-291, F-306, F-340, F-341, F-342, F-391), [release checklist](../releases/v0.4.0.md)

## Goals

- See three repairs and the questions of F-306 in the real app, by keyboard, and what is typed as a dialog opens (F-342).

## Conditions

- One Windows laptop, a debug build of 44af43dd, 14:16 to 14:18 and 14:46. Nobody used the laptop. No screen reader ran.
- A driver sent the keys to the page only. The app played at -60 dB, and the meter was read; nobody listened.

## Results

| Point | Result |
|---|---|
| Rate in the Inspector (F-340) | After Tab the old text is selected. A typed 6 and Enter are in the spec. The sound stays at 19.9 s until Apply in the Spec tab, as F-291 says, and then lasts 10.1 s |
| Reset of the rate (F-340) | It takes the rate out of the spec, the app says "Reset to default: Pace.", and the sound plays. The default is named, and then there is no reset |
| Presentation with a scale to Analysis (F-341) | The scale goes, the app says so, and one Undo brings back both. The spec compiles |
| Questions: close data, unsaved work, a live stream, relink (F-306) | The text describes each dialog, Cancel has the focus, and Escape gives the focus back to the button |
| Typing at once (F-342) | Six times Ctrl+O with a path of 99 letters, twice the palette with a command, after a press as by a screen reader and after Space. The first letter came 15 to 41 ms after Ctrl. Every key was in the field, the right file or command opened, and the button behind was not pressed |

- **One check failed, by the script's mistake:** it expected a shorter sound right after the new rate, without Apply. It had failed on the mock page before, and that was put down to the mock's fixed length without looking. The second run, at 14:46, went through the field step by step.
- **New, low:** the rate field refuses its own text with another number in it (F-391).
- **Said:** the app announces nothing after a new rate or an unreadable one. The field's value text changes, and the error describes the focused field. By 08 §4 NVDA reads both by itself; that was not heard for this field.

### Not checked

- Whether F-342 failed in the real app without the repair: no build without it was run.
- The reset of the reference tone, and the palette's mode commands (F-341).
- The other questions of F-306: recovered work, the data choice on Save, a chart image.

## Next steps

- [x] F-391 in the next batch: repaired the same day, with the same fault in ranges in MIDI.
- [ ] F-342 with NVDA: a button pressed in browse mode, then the palette's shortcut and typing at once.
