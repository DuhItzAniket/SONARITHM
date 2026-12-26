# 2026-12-26: Listen live, the app core

> **Date(s):** 2026-12-26. **Phase:** C05 lane, B06-T06 and B06-T07 code. **Author:** ECHOMETRIC lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md) · [ADR-0017 "Listen live"](../../decisions/0017-ipc-protocol-v1.md)

## Context and phase

- "Listen live" gives the live engine its first control. Its design (Lane U) names nine things in the app core that would make it say or play something untrue. B05 and PLOTSONA added more in their reviews.

## What was done

- **A test for each point came first.** 13 of 15 failed as the design said. The fixed domain (point 2) was already in the setup's spec.
- **Two more were found on the way.** A field name such as `Temp (°C)` made an invalid spec, here and in "Choose what to hear". A restarted sensor would have been silent until its clock caught up ([F-266](../../research-paper/findings-log.md)).
- **A minute along the app's own path** (T-14): a growing file is offered, connected, set up with the suggested sound and heard, and its sensor restarts halfway. It showed that the fix of F-266 cut off the last rows before the restart ([F-267](../../research-paper/findings-log.md)). Now each row written is heard once and in order.
- **Filters:** "Listening live…" ends with "Filters are off." when one was on.
- **Wide windows measured** with new options of the stream soak ([F-268](../../research-paper/findings-log.md)).
- **A window for every live spec** ([ADR-0021](../../decisions/0021-spec-v0.2.md), amendment): 30 seconds of sound when the spec has none, with one warning, and a refusal of windows over 6 hours.
- **A slow sensor and a gap** ([F-269](../../research-paper/findings-log.md)). The coordinator asked for a sensor with one row a minute. Only its first row was heard. The cause was in the audio engine, and any stream that paused for more than two seconds stayed silent for good.
- **"No new data" waits for the stream's usual gap**, three times over, from 10 seconds to 5 minutes, so a sensor with one row a minute does not get it every minute ([ADR-0017](../../decisions/0017-ipc-protocol-v1.md)).
- **One session.** Listening has one state in the transport: waiting, being announced, sounding, run dry. Every way out goes through one function, which unloads and says so.
- **C05-T14's rule for live windows is gone.** Filters are cleared when listening starts, as PLOTSONA's review asked: a filter on a file's "temp" silenced a stream's "temp", with no way to lift it.

## Results

On 6d432b52, on HW-01:

- **Tests:** 1,778 workspace tests, the doctests, 31 desktop host tests and 316 frontend unit tests pass, and so do clippy, the type checks and the linters. The one-minute run with the restart passes; it is ignored by default and was started by hand.
- **Audio:** all 17 golden cases are identical, at all block sizes, and all 129 replication files match. The no-allocation tests and the 60 s null-device soak pass.
- **Stream soak:** 130 s at 1,000 rows a second: no row lost, and the playhead never stopped or jumped.
- **Not run on this branch:** E2E, Python, MSRV and WebAssembly. They come with the joined branch. No person has listened to a live stream yet, and no real sensor was used.

## Decisions

| Decision | Why | Record |
|---|---|---|
| Status and stream messages are spoken when nothing sounds (INFER) | "Waiting for data" and "No new data" would come after the pause, or never | [keyboard §9.2](../../design/keyboard-and-navigation.md) |
| No protocol change to refuse a compile the user did not ask for | A compile of the stream's own spec no longer ends listening | [ADR-0017](../../decisions/0017-ipc-protocol-v1.md) |
| Refusals of the explorer are said as errors, politely | A response would pause the live sound, and a status text would wait for a pause | This entry |

## Next steps

- [ ] A person listens to a live stream (HP-11, HP-21).
