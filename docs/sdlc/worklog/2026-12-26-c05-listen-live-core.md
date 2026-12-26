# 2026-12-26: Listen live, the app core

> **Date(s):** 2026-12-26. **Phase:** C05 lane, B06-T06 and B06-T07 code. **Author:** ECHOMETRIC lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md) · [ADR-0017 "Listen live"](../../decisions/0017-ipc-protocol-v1.md)

## Context and phase

- "Listen live" gives the live engine its first control. Its design (Lane U) names nine things in the app core that would make it say or play something untrue. B05 and PLOTSONA added more in their reviews.

## What was done

- **A test for each point came first.** 13 of 15 failed as the design said. The fixed domain (point 2) was already in the setup's spec.
- **Two more were found on the way.** A field name such as `Temp (°C)` made an invalid spec, here and in "Choose what to hear". A restarted sensor would have been silent until its clock caught up ([F-266](../../research-paper/findings-log.md)).
- **One session.** Listening has one state in the transport: waiting, being announced, sounding, run dry. Every way out goes through one function, which unloads and says so.
- **C05-T14's rule for live windows is gone.** Filters are cleared when listening starts, as PLOTSONA's review asked: a filter on a file's "temp" silenced a stream's "temp", with no way to lift it.

## Results

@@RESULTS@@

## Decisions

| Decision | Why | Record |
|---|---|---|
| Status and stream messages are spoken when nothing sounds (INFER) | "Waiting for data" and "No new data" would come after the pause, or never | [keyboard §9.2](../../design/keyboard-and-navigation.md) |
| No protocol change to refuse a compile the user did not ask for | A compile of the stream's own spec no longer ends listening | [ADR-0017](../../decisions/0017-ipc-protocol-v1.md) |
| Refusals of the explorer are said as errors, politely | A response would pause the live sound, and a status text would wait for a pause | This entry |

## Next steps

- [ ] A person listens to a live stream (HP-11, HP-21).
- [ ] A spec without a `window` still compiles every row kept, up to 100,000 each second. The setup writes 30 seconds; a spec typed by hand may not.
