# 2026-12-27: Choosing another output says that playback paused

> **Date(s):** 2026-12-27. **Phase:** B01 (T08), B05. **Author:** B05 UI session, written by an AI agent.
> **Related:** [worklog conventions](README.md), [F-304](../../research-paper/findings-log.md)

## Goals

- Find out what a user hears when they choose another output in Preferences while a sound plays.

## What was done

- Tried it in the real app (462ce430) by keyboard: playback pauses, keeps its place and goes on with Play. Nothing was said (F-304).
- The app core now says "Audio output changed. Playback is paused.", once and politely, and only when it paused something.
- A test on the silent test output, for both cases.

## Decisions

| Decision | Why | Record |
|---|---|---|
| The message names no device | The new output opens with the next sound and could still fail | no ADR needed: local choice |
| Polite, not an error | The person has just chosen it and hears the choice first. With speech off it is only written in the list of announcements | no ADR needed: local choice |

## Next steps

- [x] Built and tested in the joined batch (857e53ae, Windows): 2,064 workspace tests passed, the new one with them.
- [x] Repeated in the real app ([worklog](2026-12-27-real-app-batch-552.md)).
- [x] An output that is gone when it is chosen: Preferences now says and shows the refusal ([worklog](2026-12-27-output-refused.md)).
