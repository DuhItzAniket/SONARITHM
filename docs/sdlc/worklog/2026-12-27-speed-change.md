# 2026-12-27: A sounding voice follows a change of speed (A05)

> **Date(s):** 2026-12-27. **Phase:** A05, B06. **Author:** AXONOTE session, written by an AI agent, not yet reviewed.
> **Related:** [F-287](../../research-paper/findings-log.md), [06 §4 and §5](../../architecture/06-audio-engine.md)

## Context and phase

- B05 found it in the real app: after a change of speed a continuous sound was out of step with the playhead. Branch `render-speed-change`, before the next pull request.

## What was done

- The voices that sound follow the transport at the start of the next block: a glide's curve, an audified series and the end of every voice. Phase, filter, envelope and level go on.
- The same holds through a plan swap, before, with and after the change.
- `Adsr::release_over` and `Adsr::trigger_from`, both additions.
- Renders at one speed are the same to the bit: five speeds are pinned to hashes from the code before, and the 51 golden cases are identical.

## Decisions

| Decision | Why | Record |
|---|---|---|
| A release that no longer fits is shortened, to 5 ms at the least | the voice ends in time, and SDR-22 holds | 06 §5 |
| The change also reaches the graph that a swap fades out | both must stay in step under the crossfade | 06 §5 |
| Soft-pad notes that are too short for their ramps at high speed stay as they are | the cure changes how such notes sound at every speed but 1 | F-287, open |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| The first version passed its tests and still had clicks | nobody had thought of the end of a series under a release, or of a swap close to the change | three rounds of review, and breaking each part on purpose to see which test notices |

## Findings to log

- F-287, logged.

## Next steps

- [x] B05's driver, scenario `glidespeed`, on a build of the joined branches (611fdaa6), and the glide after a live catch-up: all pass (F-287 has the numbers).
- [ ] Decide on short soft-pad notes at high speed.
