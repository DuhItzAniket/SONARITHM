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
| Read the Score's earcons, not the mode | Only a live stream's compile has a soundscape, so the mode alone would have silenced file specs | The same amendment |

## Findings to log

- [F-262](../../research-paper/findings-log.md): the monitoring soundscape is silent in a real compile.

## Next steps

- [ ] Build and test the branch, review the new `insights_*` snapshots, and add the golden case (ECHOMETRIC lane).
- [ ] Decide F-262's fix (coordinator).
- [ ] Decide the proposal for insight cues of excluded series (coordinator).
