# 2026-12-27: the output level is shown, and said on request

> **Date(s):** 2026-12-27. **Phase:** B01-T04 follow-up. **Author:** PLOTSONA session, written by an AI agent (Claude), coordinated by the coordinator session; no pushes.
> **Related:** [worklog conventions](README.md) · [F-239](../../research-paper/findings-log.md) · [ADR-0017 "Meter frames"](../../decisions/0017-ipc-protocol-v1.md) · [OD-37](../../planning/open-decisions.md)

## Context and phase

- Phase: B01-T04, whose meter frames no view read ([roadmap entry](../../planning/roadmap.md)).
- Starting point: nobody could see or ask whether sound went out, or when the output was limited.

## What was done

- `LevelClock` (`apps/desktop/src/transport/level.ts`) turns the frames into a reading, a limiter mark and a bar, outside React.
- `LevelMeter` in `@sonarithm/ui`, on the status line, with a story for each state.
- The command `transport.level` gives one answer from the 2 seconds before the question.

## Decisions

- **Status region, not the top bar.** With the meter, the top bar would wrap to a second row and back at the default window width of 1280 px.
- **Values in words.** Chromium shows Windows a `meter` as a progress bar, and NVDA beeps at each new percentage of one, from 110 to 1760 Hz. That would sound like data. Read in their sources, not tried [CHECK].
- **Sonification off comes from the settings in effect,** not from the transport's `muted`: S sends no clock anchor, so `muted` can be 2 s old.
- **A stalled device needs no new field:** the position in the frames stands still too.
- The answer is said over the sound (keyboard §9.2 item 4, INFER).

## Next steps

- [ ] Try the meter and the command with NVDA: beeps, the value text, the answer over the sound.
- [x] See it in the real app, with real frames (B05, 611fdaa6, Windows): the words come at the right time; at −40 and −20 dB each number is within 1 dB of the app core's highest peak of the last 2 seconds. The command answered in every state it was asked in, not in "Starting".
- [ ] Limiting in the real app: the mark, and the answer.
- [ ] After v0.4.0: frames while playback is not playing, so that a point cue shows; the answer through the app core, which can duck.
- [ ] OD-37: limiting said without being asked.
