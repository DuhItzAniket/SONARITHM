# 2026-12-26: The start of a sound was louder than the volume (A05, B01-T08)

> **Date(s):** 2026-12-26. **Phase:** A05, B01. **Author:** ECHOMETRIC session, written by an AI agent, not yet reviewed.
> **Related:** [F-310](../../research-paper/findings-log.md), [06 §10](../../architecture/06-audio-engine.md)

## Context and phase

- B05 found it in the real app while testing Listen live. Branch `loud-start`, from next-batch 9e93bdfc, before v0.4.0.

## What was done

- `Graph::set_initial_level` and `Player::open_with_levels`, both additions. The levels are in the graph before a stream opens or is rebuilt.
- The app core opens its output with the volume, or silence while sonification is off, and with the ducker down while speech is being spoken.
- Offline renders do not use either, so their samples cannot change.

## Decisions

| Decision | Why | Record |
|---|---|---|
| `Player::open` stays as it is, at 0 dB | the CLI has no volume, and the change is only an addition | 06 §10 |
| The ducker at opening too | an output opened while something is spoken was 20 dB too loud until the speech ended | A11Y-20 |

## Findings to log

- F-310, logged.

## Next steps

- [ ] B05's driver, scenario `volume`, on the real app.
