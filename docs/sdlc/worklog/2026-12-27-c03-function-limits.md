# 2026-12-27: Limits for the search of a function's critical points (C03)

> **Date(s):** 2026-12-27. **Phase:** C03. **Author:** ECHOMETRIC session, written by an AI agent, not yet reviewed.
> **Related:** [F-316, F-317](../../research-paper/findings-log.md), [ADR-0028](../../decisions/0028-function-expression-language.md), [07 CURVASONA](../../architecture/07-engines.md)

## Context and phase

- F-316: the search could take minutes, a list was cut without a word, and a function could be called undefined where it had not been evaluated. Branch `function-search-limits`, from 58e45dca.

## What was done

- Work is counted in nodes of the expression, with more for powers, calls and sines of large numbers. Sampling, the scan for poles and the search for critical points have a budget each; the samples come first.
- The scan and the search go from left to right. Where one stops, a last entry covers the rest: "not listed" (the list is full, `SNR-ENG-408`, new) or "not searched" (`SNR-ENG-407`).
- The summary, the list, the command line and the explorer say up to which x they count. The entry is not counted and has no cue.
- "Undefined" is said only where the function was evaluated.
- The table notes the grid it was sampled on, so that a compile searches the same points and lists the same as the function.
- Three independent reviews found faults that the tests had not seen; they are fixed, with tests (F-317). The end of a list is also no event in a Monitoring soundscape, and is left out of the explorer's positions.

## Decisions

| Decision | Why | Record |
|---|---|---|
| Count nodes, not evaluations or time | One evaluation can cost 2,000 times another; time would make results differ between machines | F-317, ADR-0013 |
| 300, 90 and 250 million units | The slowest function found stays near 2 s and no ordinary one loses anything; a choice, `INFER` | F-317 |
| Note the grid outside the `snr.*` keys | those are part of the data's fingerprint, and every saved function would have warned | 07 CURVASONA |
| Refuse when the samples alone cost too much | Fewer samples than asked for would change the sound without a word | `SNR-ENG-404` |

## Checked in the real app (B05, 611fdaa6, Windows, debug build)

- `sin(100*x)` says "only up to x = 0.4555. The list is full; there are more after that", and is the same after saving and opening the project. 100 terms of `x^x` at 100,000 samples are refused after 0.07 s, with the number that is possible.
- The 2 seconds of F-317 are not confirmed there: expressions just under the limit took 7.7 to 9.5 s, in a build without optimisation.
- Nothing is said while it computes, and the spoken summary begins with the whole expression (405 and 805 characters here).

## Next steps

- [ ] Time a costly function in a release build of the app.
- [ ] A shorter spoken summary for a long expression, and a word while the app computes.
- [ ] After v0.4.0: a job outside the app's lock that can be cancelled. ADR-0017 needs a text first.
- [ ] A compile with `critical-points` searches again what opening the function has searched.
- [ ] C05-T15: fields of a JSON stream in the order they are sent (in the plan).
