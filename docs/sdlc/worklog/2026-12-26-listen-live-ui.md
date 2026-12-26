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
- A project that plays a stream says what to do when it is opened, and can keep its sound settings for a stream with another address. Save as and the unsaved-changes question say that received data is not saved.
- The tests of corrections while listening (`points.spec.ts`) now listen as a person does. That showed that a correction only has a sound to wait for after Undo has brought the chart's spec back, as PLOTSONA's review said.
- The mock host's streams are in `mock-live.ts`. Tests can only do what happens outside the app: rows come, or stop coming, a connection is lost. What is loaded and heard follows from the commands the UI sends.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| "Stop all audio" showed its effect late | the UI ignored the state in its reply and waited for the clock | it takes the reply |
| The focus did not always reach the new stream's button after Connect | the UI waited 150 ms, and on a slow render the closing dialog gave the focus back later than that | it waits until the dialog has gone, and leaves the focus alone if the person has pressed a key meanwhile |
| Closing the consent prompt gave the focus to "Select an item" for a moment | the dialog went back to its first form while it closed | it starts afresh when it opens |
| The test that CodeMirror loads on demand failed each time | browsers keep 250 resource entries, and the development server had loaded 244 before the editor | the test asks for a larger buffer |

## Checks

- Browser tests in Chromium and WebKit: 617 of 622 passed in the full run, and 2 were skipped as before. The other 3 were tests: two used the removed `monitor()`, and one focused a button that was still disabled. They pass now, with every test of their two files.
- 239 unit tests, lint, types and axe pass.

## Open

- `loadScore()` in the mock host still loads a Score that no command made; the transport, scrub and points tests use it.
- One script for the mock host and the real app core, so that the two cannot drift apart, is not written.
- `live_notice` has no reader in the UI. The design has the app core announce a window that fails; its entry in the reachability test can become a deliberate one once part B does that.
- Not heard with a screen reader. No run of the real app.
