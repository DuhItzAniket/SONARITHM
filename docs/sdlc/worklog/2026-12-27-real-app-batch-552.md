# 2026-12-27: The newest parts of #552 in the real app

> **Date(s):** 2026-12-27. **Phase:** B05. **Author:** B05 UI session, written by an AI agent.
> **Related:** [worklog conventions](README.md), [findings log](../../research-paper/findings-log.md) (F-248, F-258, F-295, F-297, F-298, F-299, F-304, F-305)

## Goals

- Check in the real desktop app what #552 brought since the build of 462ce430.

## Conditions

Debug build of 1a1e681a on one Windows laptop, on mains power, with nobody at it. The app played at -60 dB. The keys and mouse moves went to the page only. The text was enlarged by the page's root font size, not by the setting of Windows. No screen reader was running. The runs without sound went beside a build; the ones with sound waited for its end.

## Results

| What | Checks passed | Not passed |
|---|---|---|
| Another output chosen while a sound plays (F-304) | 9 of 9 | |
| Nothing over dialogs, menus, lists and opened sides (F-305) | 49 of 49 | |
| Layout, F6 and Inspector as the text grows; focus as the window changes (F-248, F-299) | 51 of 54 | the focus goes out of view as the text grows (F-249, below) |
| Menus and lists in a small window, dialog over a dialog, Ctrl+End with the mouse moving, points table (F-297, F-298, F-295) | 44 of 44 | in the first run 43 of 44: the driver expected a point of lowest confidence in a chart that has none |
| Audification of slow data (F-258) | 38 of 39 | the app's own meter showed no level for the sound of 0.046 s (below) |
| Every control with text at 200 %, repeated | 27 of 30 | three times the same: the spec editor at 1280 x 800 px (F-249, below) |

## Evidence for F-249: what has the focus goes out of view

F-249 is logged and repaired on another branch. In this build:

| Focus on | Change | Where the control is | What the region shows |
|---|---|---|---|
| "Close temps.csv" in Project | text from 150 to 200 % at 1280 x 800 px | 617 to 673 px | 289 to 545 px |
| The first field of the Inspector, its sections open | text from 100 to 150 % at 1280 x 800 px | 837 to 879 px | 103 to 540 px |
| The same | text from 150 to 200 % | 1575 to 1631 px | 289 to 545 px |

The focus stays on the control each time. A change of the window's width alone kept it in view.

**The spec editor.** At 1280 x 800 px with 200 % text the layout is Narrow and the workspace is 256 px high. When the editor takes the focus, the workspace does not scroll to it, and only about 80 px of the editor show, a line and a half. In the mock page, two presses of ArrowDown brought the text cursor's line into view. In the build of 462ce430 the same check passed, because the layout was still a wider one there.

## Evidence for F-307: the File menu under a resting mouse

F-307 is logged and repaired on another branch. In this build, with two recent projects in the list and the pointer resting where "Open recent" comes, Enter on "File" opened the menu with the focus on "New project". Within a second "Open recent" had opened by itself and its popover had the focus. ArrowDown, pressed twice, did nothing. Escape closed the submenu, and the focus was on "New project" again. Three of three times at 1280 x 800 px, and in both runs at 640 x 480 px with 200 % text.

## Slow data

| File | Rows | k | Length | Played |
|---|---|---|---|---|
| Ten years of hours | 87,672 | 28,800,000 | 10.959 s | to the end, no underrun |
| Ten years of days | 3,653 | 691,200,000 | 0.457 s | to the end, no underrun |
| One year of days | 365 | 691,200,000 | 0.046 s, with the note on a click | it goes out, the first time 19 dB quieter (below) |
| Ten years of months | 120 | none | refused: "The rows are too far apart for audification: 30 days on average. Play the data as notes instead." | |

- Opening the calculator says nothing by itself. A k that was typed is read out once. When the field is emptied, the reason is said once.
- **"Choose what to hear" refuses the ten years of hours**, in 0.3 s and in words: 87,672 notes at 3 a second last 8.1 hours, and a Score may last 6. The largest file of hours that works has 64,800 rows (tried with the command-line program of 9573900a). The message advises to change the pace or to raise the budget, and the dialog offers neither.
- **"Apply k to track a"** says "Track a now plays at speed-up k 57,600,000.", but the sound keeps its length until the spec is applied in the Spec tab. Pressing Play right after it still played the old 0.046 s, and no compile was sent. This is known (F-291).
- **The sound of 0.046 s**, played four times, with the level that Windows measures for the app alone (the app at -60 dB):

  | Play | Windows, peak | The app's own meter |
  |---|---|---|
  | 0.457 s, twice | -81.0 dB both times | -81.0 dB both times |
  | 0.046 s, first | -100.1 dB | nothing |
  | 0.046 s, second to fourth | -81.0 dB each | nothing, -81.0 dB, nothing |

  The first play is quieter because of the start-up ramp, which protects the ears: the output starts 20 dB down and rises over 500 ms ([06 §10](../../architecture/06-audio-engine.md#10-hearing-safety-and-levels)). The sound is over before that. The app's meter publishes windows of 50 ms, so it can miss a sound shorter than that. Nothing was changed.
- **"Compiled 2 tracks, 0 seconds."** is said for the sound of 0.046 s.

## Not checked

- An output that is unplugged while Preferences is open: this needs a person and a second device.
- Text of 150 % at 1930 px, and of 200 % at 1930 and 2570 px: the screen shows 1463 px.
- The text size of Windows, any screen reader, Firefox and WebKit.
- "Next point of lowest confidence" with a chart that has such points.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| One run began with 2.5 GB of memory free beside a build, below the agreed 3 GB | The driver's queue looked at the memory before it waited for an idle computer | It looks again right before each start; the run itself was not disturbed |
| The audification stopped twice | The driver waited for a dialog that stays open to show its refusal, and would have used the data of the file before | It expects the refusal and names each file's own data |
| Two runs stopped as someone came back | As agreed | Repeated later. The settings were as before |

## Next steps

- [x] Whether the sound of 0.046 s goes out: it does (above).
- [ ] Decide whether the first play of so short a sound may stay 19 dB quieter. The ramp is a safety rule, so nothing changes without a decision.
- [ ] The words of the refusal in "Choose what to hear" (coordinator).
- [x] F-249 and F-307 again in the build that has their repairs: [both pass](2026-12-28-real-app-pr-558.md).
