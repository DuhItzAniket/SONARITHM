# 2026-12-26: Listen live, the UI (B06)

> **Date(s):** 2026-12-26. **Phase:** B06. **Author:** B05 UI session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0017 "Listen live"](../../decisions/0017-ipc-protocol-v1.md), [keyboard §5.16](../../design/keyboard-and-navigation.md), [F-239](../../research-paper/findings-log.md)

## Context and phase

- Part D of "Listen live": the button, the setup dialog and the palette commands. Branch `listen-live-ui`, from `c05-live-core` 841a0ab4 with `open-data-list` merged in.
- This UI was built against the behaviour that ADR-0017 describes, before the app core's part B existed. Part B (`c05-live-core` b825fc9a) is merged here since, and the mock host was compared with its code and tests. The two were run together in the real app later the same day (see Checks).

## What was done

- "Listen live" on each stream, "Set up live listening…", and the setup dialog over `stream_fields` and `spec_live`.
- The transport's Play, Pause and Stop work while a stream is heard, before its first data too. The plot, the table and the points say that they show other data.
- The spec that was replaced is compiled once when listening has ended, or when Undo brings it back after that.
- `live_start`, `live_stop`, `stream_fields` and `spec_live` have a sender now, so their entries are gone from the reachability test.
- When listening cannot start, or is cancelled while it starts, the setup is undone, and the old spec and sound are back (Lane U's review). A compile for corrections that was due then is asked for again.
- A project that plays a stream says what to do when it is opened, and can keep its sound settings for a stream with another address. Save as and the unsaved-changes question say that received data is not saved.
- The tests of corrections while listening (`points.spec.ts`) now listen as a person does. That showed that a correction only has a sound to wait for after Undo has brought the chart's spec back, as PLOTSONA's review said.
- The app core's notices about the live sound (`live_notice`) are shown beside the stream that is heard. The event names no stream and can come before `live_start` has answered, so the UI keeps what comes from the moment it sends that command.
- "Choose what to hear" says before it is used that it ends the listening, since the app core does that for any other spec. When no sound can be made then, the alert says that the live stream is no longer heard, not that nothing was changed (Lane U).
- The mock host's streams are in `mock-live.ts`. Tests can only do what happens outside the app: rows come, or stop coming, a connection is lost. What is loaded and heard follows from the commands the UI sends.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| "Stop all audio" showed its effect late | the UI ignored the state in its reply and waited for the clock | it takes the reply |
| The focus did not always reach the new stream's button after Connect | the UI waited 150 ms, and the closing dialog can give the focus back later than that. Counting frames after the dialog had gone was a guess too: WebKit gave it back 40 to 80 ms after | it waits for the focus to be given back, which is an event, and leaves it alone if the person has pressed a key meanwhile |
| The focus jumped from the chart explorer back to the stream's button, now and then | a key pressed after the dialog had gone but before the next frame did not cancel the waiting focus, which then outlived the next dialog too | a key or a press looks at the page itself, and another dialog ends the wait |
| Closing the consent prompt gave the focus to "Select an item" for a moment | the dialog went back to its first form while it closed | it starts afresh when it opens |
| The test that CodeMirror loads on demand failed each time | browsers keep 250 resource entries, and the development server had loaded 244 before the editor | the test asks for a larger buffer |

## Checks

- Browser tests in Chromium and WebKit: 617 of 622 passed in the full run, and 2 were skipped as before. The other 3 were tests: two used the removed `monitor()`, and one focused a button that was still disabled. They pass now, with every test of their two files.
- 239 unit tests, lint, types and axe pass.
- On the joined branch (c4513028), the full browser run: 665 of 668 passed, 2 were skipped, and 1 failed because of a race in its own test, fixed in b651e2a0. On 9e93bdfc with that fix, the 356 tests nearest to what had changed passed.
- **The real app**, a Windows debug build of 83940ca2, driven over WebView2's debugging port on growing test files: gaps of 10 and 16 s, a clock that starts again, a cancelled start, "Choose what to hear" while listening, an event, an alarm, and one row a minute for 4 minutes. All passed, after two checks of the driver were corrected; the slow run was not repeated after that. The meter and the announcement log were read; nobody listened.
- That run also found that the first sound after the output opens ignores the volume for up to 10 ms. It is older than this work, and is being fixed on `loud-start`.

## Open

- `loadScore()` in the mock host still loads a Score that no command made; the transport, scrub and points tests use it.
- One script for the mock host and the real app core, so that the two cannot drift apart, is not written.
- Undoing a failed setup changes the mode back, so the app core also says "Analysis mode." after the alert.
- Not heard by a person, nor with a screen reader. No real sensor, and no other kind of stream than a file, was tried in the real app.
