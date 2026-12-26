# 2026-12-26: Listen live, the UI (B06)

> **Date(s):** 2026-12-26. **Phase:** B06. **Author:** B05 UI session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0017 "Listen live"](../../decisions/0017-ipc-protocol-v1.md), [keyboard §5.16](../../design/keyboard-and-navigation.md), [F-239](../../research-paper/findings-log.md)

## Context and phase

- Part D of "Listen live": the button, the setup dialog and the palette commands. Branch `listen-live-ui`, from `c05-live-core` 841a0ab4 with `open-data-list` merged in.
- The app core's part B is not done: `live_start` still ignores `play`, and Stop, unloading and `liveWaiting` behave as before. This UI is built and tested against the behaviour that ADR-0017 describes. **It does not work in the real app until part B is in.**

## What was done

- "Listen live" on each stream, "Set up live listening…", and the setup dialog over `stream_fields` and `spec_live`.
- The transport's Play, Pause and Stop work while a stream is heard, before its first data too. The plot, the table and the points say that they show other data.
- The spec that was replaced is compiled once when listening has ended, or when Undo brings it back after that.
- `live_start`, `live_stop`, `stream_fields` and `spec_live` have a sender now, so their entries are gone from the reachability test.
- The mock host's streams are in `mock-live.ts`. Tests can only do what happens outside the app: rows come, or stop coming, a connection is lost. What is loaded and heard follows from the commands the UI sends.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| "Stop all audio" showed its effect late | the UI ignored the state in its reply and waited for the clock | it takes the reply |
| The test that CodeMirror loads on demand failed each time | browsers keep 250 resource entries, and the development server had loaded 244 before the editor | the test asks for a larger buffer |

## Open

- Reopening a project that plays a stream, the texts of Save as and of the close question, changes to the spec in the Inspector while listening, and the lost connection are not tested or not built yet.
- `monitor()` in the mock host still puts it in a state no user can reach; `points.spec.ts` uses it.
- Not heard with a screen reader. No run of the real app.
