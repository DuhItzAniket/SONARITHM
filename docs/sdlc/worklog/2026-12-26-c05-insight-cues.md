# 2026-12-26: C05-T04, insight cues after the merge: captions and Monitoring

> **Date(s):** 2026-12-26. **Phase:** C05. **Author:** ECHOMETRIC lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md)

## Context and phase

- Phase: C05 — [roadmap entry](../../planning/roadmap.md)
- Starting point: C05-T04 was written and unbuilt. `b05-project-ui` and `next-batch` were merged into it by reading. The reading found four problems with the insight cues.

## What was done

Written before the builder was free, then built and tested on 2026-12-26 (*Batch build*, below).

- An insight spoken by `"cue": "speech"` is captioned once in the WebVTT sidecar, not twice. A merged spoken cue is one caption.
- In Monitoring, an insight that the soundscape sounds gets no second earcon. SONOTRACE's event earcons carry the row they are about.
- The limit of filtered audification is recorded in [RFC-0009](../../rfcs/0009-echometric-insights-in-the-score.md).

## Batch build

`c04-unknown-preset` (with `next-batch` and `b05-project-ui`), `b05-native-announce` and `c02-cursor-after-edit` were merged into `c05-t04-insights` and built on Windows (HW-01), offline. Three later sets of fixes came in afterwards: preferences (`d9e140af`), corrections during live monitoring (`37a7b22f`), and what an agent's NVDA run found (`93411dec`). The Rust tests, lints, doctests and generated files were checked again at `7b5c4258`, after which no Rust source changed. The desktop and frontend rows are from `93411dec`. The other rows are from the first build.

| Check | Result |
|---|---|
| Workspace tests | 1,683 passed, 10 ignored |
| Lints, rustdoc, doctests, dependency rules, licences, generated files | Pass, no diff |
| MSRV, WebAssembly build, locked fuzz manifests | Pass; the fuzz targets were not built or run |
| Golden audio | The 17 existing cases are identical at every block size; `insight-cues` is new |
| Replication | All 129 files match |
| Allocation tests and the 60 s soak | No allocating or late callbacks; 2 underruns on the null device (reported, not gated) |
| Desktop debug build, lints and tests | Pass (31 tests) |
| Desktop smoke run | Pass. Two reported budgets are over in this debug build, which does not gate them: PB-08 redraw p95 9.6 ms (budget 8 ms), and 523 MB of private memory (budget 500 MB, F-231) |
| UI Automation check | Pass: the 3 expected elements, and no unnamed control |
| Python wheel and tests | 28 passed (Python 3.14) |
| Frontend types, lints, unit tests, stories | Pass (294 unit tests, 67 story tests in each of 4 themes) |
| E2E, headless Chromium and WebKit | 491 passed, none retried |

- The five `insights_*` snapshots were read against their input and accepted. No other snapshot moved because of this lane.
- The build needed small fixes only: lints in the new tests and two Markdown errors.

## Decisions

| Decision | Why | Record |
|---|---|---|
| One earcon per insight in Monitoring | The soundscape carries the salience of events (SDR-35) | RFC-0009 §3 amendment 2026-12-26 |
| A plan swap crossfades with gains that add to 1 | Without the start-up ramp, two limited graphs could add up to about +5 dB over the ceiling (HS-02) | [06 §4](../../architecture/06-audio-engine.md#4-real-time-communication), *Swap crossfade* |
| Read the Score's earcons, not the mode | Only a live stream's compile has a soundscape, so the mode alone would have silenced file specs | The same amendment |

## Findings to log

- [F-262](../../research-paper/findings-log.md): the monitoring soundscape is silent in a real compile.
- [F-263](../../research-paper/findings-log.md): every live window takes the whole mix 20 dB down for half a second and restarts every sounding voice. Found while checking what F-262's fix would make audible.
- [F-264](../../research-paper/findings-log.md): one outlier gives two change points. Found while reviewing the `changepoints` snapshot.

## Next steps

- [x] Build and test the branch, review the new `insights_*` snapshots, and add the golden case (ECHOMETRIC lane).
- [ ] Listen to the golden case `insight-cues` (HP-21, owner or co-design partners).
- [ ] F-264: measure `changepoints` on series with lone outliers, then propose a fix (ECHOMETRIC lane).
- [x] Run the tests for F-262 and F-263 on the code before the fix (ECHOMETRIC lane). Both are confirmed at `dc94dfbc`: the soundscape had no events, a swap took the mix down by 17.2 dB, and the bed restarted. The fix for the level stays in the batch.
- [ ] Hand sounding voices over in a plan swap, F-263's second half, on the branch `c05-f262-live-bed`: after this batch and before C05-T14 (approved by the coordinator, 2026-12-26). F-262's fix waits for it. If it misses v0.4.0, Monitoring ships without its soundscape, as the release notes now say.
- [ ] C05-T14, insight cues of excluded series: approved 2026-12-26 and written into RFC-0009 and ADR-0017. Implement it on its own branch after this batch, before v0.4.0.
