# 2026-12-26: C05-T14, insight cues follow the excluded series

> **Date(s):** 2026-12-26. **Phase:** C05. **Author:** ECHOMETRIC lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md) · [C05-T04 worklog](2026-12-26-c05-insight-cues.md) · [RFC-0009 §3](../../rfcs/0009-echometric-insights-in-the-score.md)

## Context and phase

- Phase: C05 — [roadmap entry](../../planning/roadmap.md)
- Starting point: a series taken out in the chart explorer was silent, but its insight cues still played. The Score could not say whose they were. The approved contract is RFC-0009 §3, second amendment.

## What was done

- **The Score** names the track of each insight marker (`Marker.track`, IR version 4) and times the marker on that track.
- **Playback** uses `Compiled::playback_score`, for the explorer's filters and for every live window. It leaves out the excluded series' tracks, markers and insight cues, and in Monitoring its `E-STREAM` earcons. A configured `E-ALARM` still sounds.
- **The alarm's text** names the series (`Compiled::alarm_log`).
- **Tests.**
  - A Score of two series played without the second has the markers, cues and captions of a spec that never had it.
  - The four merge cases of the RFC, for earcons and speech; and rebuilt cues equal the compiled ones, byte for byte.
  - In the app, a filter toggled twice gives back the compiled Score, and a live window has no insight of a series taken out before monitoring started. Before, only the reported list of excluded tracks was tested in live mode.
  - With the muting, the rebuild or the live exclusion taken out in turn, the matching test fails.

## Results

Built on Windows (HW-01), offline, on `c05-f262-live-bed` (`0bdf05c5`) with PR 543's fixes (`5f7d94cc`).

| Check | Result |
|---|---|
| Workspace tests | 1,700 passed, 8 ignored |
| Lints, rustdoc, doctests, dependency rules, licences, generated files | Pass, no diff |
| MSRV, WebAssembly build, locked fuzz manifests | Pass; the fuzz targets were not built or run |
| Snapshots | Only the five `insights_*` snapshots and the `insight-cues` golden Score moved, by the new `track` field and `ir_version` 4; their specs name ECHOMETRIC detectors |
| Golden audio and replication | Unchanged: all 17 cases identical at every block size, and all 129 files match |
| Allocation tests and the 60 s soak | No allocating or late callbacks; the underruns on the null device are below |
| Desktop debug build, lints and tests; Python wheel and tests | Pass (31 and 28 tests); the app was not launched |

The frontend files are those of `5f7d94cc`, so the frontend checks were not repeated.

**Underruns.** The soaks on this branch had 16 to 92 underruns, against 2 on `0bdf05c5` earlier the same day. Repeated alternately, `0bdf05c5` had 71 and 103 and this branch 92 and 25, with another session's browser tests running. So they come from the load on the machine; the branch changes no render, audio or DSP code. Neither number is a measurement to quote.

## Decisions

| Decision | Why | Record |
|---|---|---|
| The playback copy is made from the compile, not from the Score alone | A marker does not name its detector, so on a row where two series have an event the Score cannot tell an alarm's series from a chime's | RFC-0009 §3, implementation note |

## Next steps

- [ ] Decide whether the app announces a Score's alarms. Today no `E-ALARM` of a Score is spoken, for any series, so a listener hears an alarm without its name (A11Y-08; coordinator, SONOTRACE and UI lanes).
- [ ] F-264: measure `changepoints` on series with lone outliers, then propose a fix (ECHOMETRIC lane).
