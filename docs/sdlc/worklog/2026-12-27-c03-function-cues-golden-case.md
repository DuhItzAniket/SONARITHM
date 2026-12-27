# 2026-12-27: A golden case for function cues (C03)

> **Date(s):** 2026-12-27. **Phase:** C03. **Author:** CURVASONA session, written by an AI agent, not yet reviewed.
> **Related:** [RFC-0007 §2](../../rfcs/0007-function-cues-and-audification.md), [ADR-0029](../../decisions/0029-function-cues-and-audification.md), [golden cases](../../../tests/golden/README.md)

## Context and phase

- ADR-0029 left the golden case `function-cues` of C03-T04 for later. Local branch `golden-function-cues`, from `golden-audify` (e41b3d59).

## What was done

- The case `function-cues`: `2*sin(x) + sqrt(7 - x)/10 + 0.02/(x - 5.5)` from 0 to 8, one second for each unit of x, through the spec and the compiler. 7.16 s, 14 KB.
- Ten cues with all five earcons of a function. Both zeros and the asymptote stand for several features within 150 ms.
- `crates/sonarithm/tests/function_cues.rs` checks the kind and time of each cue against values computed apart from CURVASONA, and compares the Score with `score.json`. A second test renders the cues without the glide and checks when each is heard.
- The other 18 cases are unchanged, and their renders are identical.

## Decisions

| Decision | Why | Record |
|---|---|---|
| A test that renders the cues alone | the harness compares averages over whole seconds; under the glide it did not notice a missing zero in the Score, nor most cues 0.1 s off | local choice |
| The mallet, as the app plays a function | with a plain sine the harness notices a missing zero, but not a cue 0.1 s off either, and nobody hears functions that way | local choice |
| Window edges just before a row | an off-screen cue sounds at the first sampled row outside the window, up to one row late | local choice |

## Measurements

Broken on purpose, one change at a time, and put back. HW-01, Windows, debug build.

| What was broken | Noticed by |
|---|---|
| Compiler: a cue missing; all 5 ms late; a wrong kind; no merging; merging without the priorities | Score test, each |
| Render engine: no `E-ZERO` | render test; harness, but only just (centroid 1.01%, limit 1%) |
| Render engine: every earcon 10 ms late | render test; harness |
| Render engine: `E-LANDMARK` for `E-ZERO` | harness only (ΔLUFS 0.30) |
| `score.json`: each of the ten cues with each of the four other kinds (40 changes) | harness, each |
| `score.json`: each of the ten cues missing | harness, but for the two zeros |

The level of the cues, for the listening check (peaks before the loudness target and the limiter):

| Sound | Peak, dBFS |
|---|---|
| The glide | −20.7 |
| `E-UNDEFINED` | −15.5 |
| `E-ZERO` | −10.1 |
| `E-LANDMARK` | −9.4 |
| `E-OFFSCREEN` | −2.5 |
| `E-ASYMPTOTE` | −1.2 |

## Findings to log

- To be assigned: in a function with few samples, an off-screen span shorter than the distance of two rows has its cue after the function is back in the window. With 33 samples from 0 to 8, a span from 5.500 to 5.507 was cued at 5.75. With the default of 1,000 samples a cue is at most 8 ms late in 8 s. Seen while the case was made; not changed.

## Next steps

- [ ] Linux and macOS: CI's `golden` and `golden-compare` jobs.
- [ ] HP-21: listen to the case. Are the asymptote and off-screen cues, 18 to 20 dB above the glide in peak, too loud?
