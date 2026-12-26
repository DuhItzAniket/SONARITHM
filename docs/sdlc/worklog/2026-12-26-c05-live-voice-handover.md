# 2026-12-26: Sounds go on through a live window, and Monitoring has its soundscape

> **Date(s):** 2026-12-26. **Phase:** C05 (B06-T04 and B06-T07 code). **Author:** ECHOMETRIC lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md) · [C05-T04 worklog](2026-12-26-c05-insight-cues.md)

## Context and phase

- Phase: C05 — [roadmap entry](../../planning/roadmap.md)
- Starting point: the C05 batch keeps the level through a plan swap, but every sounding voice still restarted ([F-263](../../research-paper/findings-log.md)). So F-262's fix, which makes the monitoring bed audible, had to wait.

## What was done

- **Voice handover (F-263).** In a plan swap, a sound that both plans hold goes on from the same phase, filter state and envelope ([06 §4](../../architecture/06-audio-engine.md#4-real-time-communication)). This covers notes, glides, audification, earcons and live cues. External (SoundFont) notes stop, as after a seek.
- **The soundscape sounds (F-262).** The compiler sets the Score's duration before the context providers, so SONOTRACE's bed and event earcons are in a compiled Monitoring stream.
- **Tests.**
  - A bed made of real compiled windows, placed on the timeline as the app does, is unchanged through three swaps and as loud after the first window's end.
  - The same check for four hand-made windows, a mallet note, a sine note, an earcon, a live cue and a live earcon.
  - A track that the new plan drops fades out without a click.
  - With the handover, the live-cue copy or the live-earcon copy taken out in turn, the matching tests fail.

## Results

Built on Windows (HW-01), offline, on the C05 batch (`3473d196`).

| Check | Result |
|---|---|
| Workspace tests | 1,690 passed, 8 ignored (the tests for F-262 and F-263 are no longer ignored) |
| Lints, rustdoc, doctests, dependency rules, licences, generated files | Pass, no diff |
| MSRV, WebAssembly build, locked fuzz manifests | Pass; the fuzz targets were not built or run |
| Golden audio and replication | Unchanged: all 17 cases identical at every block size, and all 129 files match |
| True peak through one, two and three swaps | At most −1.19 dBTP (HS-02 allows −1) |
| Allocation tests and the 60 s soak | No allocating or late callbacks; 2 underruns on the null device (reported, not gated) |
| PB-03 | Met, no measurable change: [benchmarks log](../../research-paper/benchmarks-log.md) |
| Desktop debug build, lints and tests; Python wheel and tests | Pass (31 and 28 tests); the app was not launched |

The branch changes no frontend file, so the frontend checks were not repeated.

## Findings to log

- F-262 and F-263 are resolved in the [findings log](../../research-paper/findings-log.md).

## Next steps

- [ ] Listen to a live Monitoring stream for at least a minute (HP-21 with HP-11, owner or co-design partners). Nobody has heard the bed in live playback yet, and nobody can in the app: the UI has no control that sends `live_start`. This waits for that control.
- [x] C05-T14, insight cues of excluded series: [done on `c05-t14-excluded-cues`](2026-12-26-c05-t14-excluded-cues.md).
