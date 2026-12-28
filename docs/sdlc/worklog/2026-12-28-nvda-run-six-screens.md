# 2026-12-28: an agent's run with NVDA through six parts of the app

> **Date(s):** 2026-12-28. **Phase:** B05, with parts of B01, B06, B07 and C03. **Author:** B05 UI session, written by an AI agent.
> **Related:** [worklog conventions](README.md), [findings log](../../research-paper/findings-log.md) (F-306, F-308, F-309, F-237, F-238, F-294, F-329), [release checklist](../releases/v0.4.0.md)

## Goals

- Hear with NVDA what no run had heard yet: "Choose what to hear" and the audification, "Listen live", the Inspector, the spec editor, the export, and help, Find and the chart explorer.

**This is an agent's run. It does not replace a person listening, and HP-07 stays open.**

## Conditions

- NVDA 2026.3.3 on one Windows laptop, a debug build of 1df24a35, 10:30 to 10:53. A person clicked the app's window once, so that NVDA hears it, and then left the laptop alone.
- 188 steps in one app window, with a new project between the parts. The driver sent the keys to the page only. The app played at -60 dB.
- NVDA ran with a copy of its settings, with its Speech Viewer on; the saved settings were not written. Its speech was read as text.

**What such a run cannot say:**

- **Whether something was cut off.** The Speech Viewer shows what NVDA was given to say, not what was heard. In real use each key also stops NVDA's speech; the driver's keys don't.
- **How NVDA reads text by arrow keys, or echoes typing.** NVDA didn't see the driver's keys, so it was silent on ArrowDown and End in the spec editor. That is the method, not the app.
- Pace, clarity and effort.

## Results

All parts ran to the end, and the app core refused nothing unexpected. 13 of 14 checks passed. The one that did not was the script's mistake: it asked for the 8.1 hours of the hourly file, which the app refuses, so the dialog rightly stayed open with the reason.

### Faults and doubts

| # | Severity | Where | What NVDA said | What is wrong |
|---|---|---|---|---|
| 1 | High | "Connect to a live stream", the consent question | "Cancel button" | The question is missing: what will be opened, and that it is a question at all (F-306) |
| 2 | Medium | After a file is opened, "Make the sound" from the palette, Connect | The whole Project region, then the result; after opening a file, the region twice | The result comes last, after 312 to 601 characters (F-308) |
| 3 | Medium | Export, after a file was chosen | Nothing | The chosen file's name is only shown. "No file chosen yet." isn't tied to the button either (F-309) |
| 4 | Medium, seen once | Find in the table, the first match | "12, row 28", and later "12, row 13" | Row 13 is right, with the header as row 1. The table's rows are out of order in the page for a moment after a jump (F-309) |
| 5 | Low | Export starts | "Not started, Export of lev.wav, progress bar", the second time "100%" | The state from before the press (F-309) |
| 6 | Low | "Make the sound" for the first time | "… This replaces the project's spec; Undo brings the old spec back." | There was no spec. The button's description changes while the dialog closes, and NVDA reads the new one (F-309) |
| 7 | Low | A refusal in "Choose what to hear" | "alert ⚠︎", then the reason | The sign comes from the style sheet and is read (F-309) |
| 8 | Low | The list of open data | "days.csv60 rows" | No space between the name and the count (F-309) |
| 9 | Low | Mode in the Inspector | The sentence about Analysis three times | Group, description and option carry the same text (F-309) |
| 10 | Open | Enter on Play | Nothing | The button's name should change to "Pause" and back, and NVDA should read it. This step did not record whether it played (F-309) |

### NVDA's own ways, heard again

- A dialog's title, and often its first controls, are said twice, now also in ordinary dialogs. In two of them NVDA went on to the next field by itself, about 9 and 12 s later. After a dialog closes, one control that doesn't have the focus is named first, such as "Stop" or "Forward 5 seconds" (F-237).
- A description that changes on the focused control is read again: "Checking the spec.", "33 notes." in the spec editor, and the note of the speed-up k (F-238; 08 §4 says why these stay).
- A switch says "off", then the app says "Braille off".

### Passed

- **On the way to Play (F-329):** after "Make an audification", with Loop used last, NVDA said the result and then "Play button". Loop was not read. One time only.
- **Alarms (F-294):** "Alarm: outlier. load. 400" came once each time: with nothing open, with Preferences open, with its list of Theme open, and with the File menu open.
- **The command palette:** the count, then the active result with its place, "Choose what to hear… 1 of 1". While typing, only the last count.
- **"Choose what to hear":** each field with its description, the refusal with its reason and the way out, and help on F1 over it. "Nothing to play yet" says where to go.
- **The audification calculator:** the k, the length and the band after a typed k, "Track audification now plays at speed-up k 57,600,000." and Undo.
- **"Listen live":** the button says that it asks first; every field of the setup; start, stop and start again; Apply while it is heard says when the change is heard.
- **The Inspector:** every control has a name, role and state, and many have a description. Changing the mark says what it removed. Presentation and Analysis mode are said.
- **The spec editor:** F8 and Shift+F8, the error on Apply with its cause, and Enter in Diagnostics, which goes back to the line.
- **Export:** the start once, and the result once with length, rate, loudness and the sidecar.
- **Help, Find and explorer:** help on a tab and in the table, the shortcuts, "Match 1 of 1.", "This is the only match.", "No cell matches …", the points, `w`, speech off and on.
- **The output level:** "Not playing." and "Playing, very quiet: below -60 decibels. …".

### Not checked

- "Choose what to hear" that fails while a stream is heard: no data was open then, and the dialog said so.
- Whether another output pauses the sound with a word (F-304): the 13 s of sound were probably over.
- The system's own dialog for the export file: the driver answered in its place. After the real one, NVDA may read the button again.
- Narrator, braille on a display, the contrast themes, the native announcer route.

## Next steps

- [x] F-306, F-308 and F-309 repaired in the next batch, on the coordinator's word; the findings say how and with which tests.
- [x] A short run with NVDA of only these points, on a build with the repairs: [2026-12-28](2026-12-28-nvda-run-of-the-repairs.md).
- [ ] A person with NVDA: text by arrow keys in the spec editor, Enter on Play, and anything cut off (HP-07).
