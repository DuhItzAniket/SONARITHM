# 2026-12-27: A golden case for audification (C03)

> **Date(s):** 2026-12-27. **Phase:** C03. **Author:** CURVASONA session, written by an AI agent, not yet reviewed.
> **Related:** [F-258](../../research-paper/findings-log.md), [RFC-0007 amendment 4](../../rfcs/0007-function-cues-and-audification.md), [ADR-0030](../../decisions/0030-deterministic-audification-resampler.md), [golden cases](../../../tests/golden/README.md)

## Context and phase

- C03-T05 was merged without its golden case, so no case held an audification. Local branch `golden-audify`, from 1a1e681a.

## What was done

- The case `audify-slow`: 20 weeks of hourly values from a formula, through the spec and the compiler, audified with no k. k is 28,800,000, which was refused before RFC-0007 amendment 4. The sound lasts 0.42 s.
- `crates/sonarithm/tests/audify_slow.rs` holds the formula and compares a fresh compile with `score.json`. As in every case, the audio itself is not stored, only its hash and measurements (OD-08).
- The other 17 cases are unchanged, and their renders are identical.

## Decisions

| Decision | Why | Record |
|---|---|---|
| 20 weeks, not a year | 0.42 s is just enough for a loudness (a gating block is 0.4 s), and the case stays at 21 KB | local choice |
| Whole numbers with 8 as the largest | every sample is a number of eighths, so the Score holds no rounding | local choice |
| A strong 3-hour cycle, 2,667 Hz | a wrong interpolation puts an image of it at 5,333 Hz | local choice |
| The tolerances of the other cases | nothing is known yet about this case on Linux and macOS | testing-strategy §5.2 |

## Measurements

The code was broken on purpose, one change at a time, and put back. HW-01, Windows, debug build.

| What was broken | Noticed by | Result |
|---|---|---|
| the largest k is 1,000,000 again | Score test | refused, `SNR-ENG-463` |
| k is 1% larger | Score test; harness | another k; 19,960 frames, not 20,160 |
| nearest sample instead of the sinc | harness | ΔLUFS 0.11 (limit 0.1); centroid 5,449 Hz, not 1,797 Hz |
| linear interpolation | harness | ΔLUFS 2.24; centroid 2,411 Hz |
| no resampling | harness | ΔLUFS 6.69; centroid 9,107 Hz |
| low-pass at half the band | harness | ΔLUFS 7.65; centroid 387 Hz |
| 4 taps a side, not 16 | harness | ΔLUFS 0.52; centroid 1,752 Hz |
| 8 taps a side, not 16 | **nobody** | ΔLUFS 0.012 and centroid 0.08%: only the hash changes, which the harness reports and lets pass |

## Findings to log

- None. The evidence line of F-258 names the case.

## Next steps

- [ ] Linux and macOS: CI's `golden` and `golden-compare` jobs show whether the render is identical there. The resampler uses only `libm` and IEEE arithmetic (ADR-0030), so it should be, but it has not been compared before.
- [ ] If it is identical, tolerances tight enough for a slightly worse kernel are possible for this case.
- [x] The golden case for function cues (C03-T04): [next entry](2026-12-27-c03-function-cues-golden-case.md).
- [ ] Nobody has listened to the case yet (testing-strategy §5.3).
