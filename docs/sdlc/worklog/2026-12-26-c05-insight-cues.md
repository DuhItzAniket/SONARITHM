# 2026-12-26: C05-T04, insight cues after the merge: captions and Monitoring

> **Date(s):** 2026-12-26. **Phase:** C05. **Author:** ECHOMETRIC lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md)

## Context and phase

- Phase: C05 — [roadmap entry](../../planning/roadmap.md)
- Starting point: C05-T04 was written and unbuilt. `b05-project-ui` and `next-batch` were merged into it by reading. The reading found four problems with the insight cues.

## What was done

Nothing below has been compiled or tested yet.

- An insight spoken by `"cue": "speech"` is captioned once in the WebVTT sidecar, not twice. A merged spoken cue is one caption.
- In Monitoring, an insight that the soundscape sounds gets no second earcon. SONOTRACE's event earcons carry the row they are about.
- The limit of filtered audification is recorded in [RFC-0009](../../rfcs/0009-echometric-insights-in-the-score.md).

## Decisions

| Decision | Why | Record |
|---|---|---|
| One earcon per insight in Monitoring | The soundscape carries the salience of events (SDR-35) | RFC-0009 §3 amendment 2026-12-26 |
| A plan swap crossfades with gains that add to 1 | Without the start-up ramp, two limited graphs could add up to about +5 dB over the ceiling (HS-02) | [06 §4](../../architecture/06-audio-engine.md#4-real-time-communication), *Swap crossfade* |
| Read the Score's earcons, not the mode | Only a live stream's compile has a soundscape, so the mode alone would have silenced file specs | The same amendment |

## Findings to log

- [F-262](../../research-paper/findings-log.md): the monitoring soundscape is silent in a real compile.
- [F-263](../../research-paper/findings-log.md): every live window takes the whole mix 20 dB down for half a second and restarts every sounding voice. Found while checking what F-262's fix would make audible.

## Next steps

- [ ] Build and test the branch, review the new `insights_*` snapshots, and add the golden case (ECHOMETRIC lane).
- [x] Run the tests for F-262 and F-263 on the code before the fix (ECHOMETRIC lane). Both are confirmed at `dc94dfbc`: the soundscape had no events, a swap took the mix down by 17.2 dB, and the bed restarted. The fix for the level stays in the batch.
- [ ] Hand sounding voices over in a plan swap, F-263's second half, on the branch `c05-f262-live-bed`: after this batch and before C05-T14 (approved by the coordinator, 2026-12-26). F-262's fix waits for it. If it misses v0.4.0, Monitoring ships without its soundscape, as the release notes now say.
- [ ] C05-T14, insight cues of excluded series: approved 2026-12-26 and written into RFC-0009 and ADR-0017. Implement it on its own branch after this batch, before v0.4.0.
