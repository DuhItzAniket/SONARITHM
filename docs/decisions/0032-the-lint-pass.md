---
status: accepted
date: 2026-11-26
decision-makers: ["coordinator session, under @DuhItzAniket's delegation"]
consulted: ["ECHOMETRIC session (C05 phase plan, D2)"]
---

# 0032 · The lint pass: a core `Linter` that reads the compile and writes nothing to the Score

## Context and problem statement

C05-T07 makes perceptual lint real. It covers the rules [RFC-0004](../rfcs/0004-spec-v0.2.md) §4 lists (SDR-14, 17, 19, 21, 23, 26, 27, 28, 39 and A11Y-14), moves NUMISONA's perceptual warnings into it (the [A06 phase review](../sdlc/reviews/A06-phase-review.md) follow-up), and applies the spec's `lint` key: levels, suppressions and `experimental`. [ADR-0014](0014-capability-trait-signatures.md) made lint a `Shaper`, the last stage of 05 §2, and fixed `Shaper` as working "on the `Score` only". Two things don't fit:

- **Inputs.** A shaper gets `&mut Score` and the compile context, nothing else.
  - SDR-21 counts trend reversals in a series's values.
  - SDR-14 needs the field's concept and where its polarity came from.
  - Every rule needs the resolved `lint` levels and suppressions.

  None of this is in the Score.
- **The Score.** The compiler records each shaper stage it runs in `score.header.shapers`. A registered lint shaper would therefore change every Score's header and hash. C05-T07's acceptance says "Score snapshots are unchanged after the move, only diagnostics move". F-197 met the same problem when CURVASONA's context provider was recorded in every Score.

## Decision drivers

- 05 §2: "Lint always runs last and never mutates the Score." RFC-0004 §4: "Effect on the Score. None."
- C05-T07's acceptance: Score snapshots unchanged, only diagnostics move.
- AGENTS rule 4: engines depend on `sonarithm-core` types only, so not on `sonarithm-spec` for the `lint` key's types.
- One owner per rule. Every lint diagnostic carries its rule IDs (design-rules change control).

## Considered options

1. **Keep `Shaper`, widen its signature** with the spec, data and annotations, and leave lint out of `header.shapers`.
2. **A `Lint` stage reading a side channel** the compiler fills in `CompileContext`.
3. **A separate core trait, `Linter`**, run after the shapers on an immutable view of the whole compile.

## Decision outcome

Chosen: **option 3** (coordinator under the owner's delegation, 2026-11-26).

In `sonarithm-core`:

```rust
/// A lint pass (ADR-0032): it reads the finished compile and reports diagnostics. It
/// never changes the Score, and nothing about it is recorded in the Score.
pub trait Linter: Send + Sync {
    fn lint(&self, input: &LintInput<'_>, cx: &mut CompileContext) -> Result<(), CompileError>;
}

#[non_exhaustive]
pub struct LintInput<'a> {
    pub score: &'a Score,                 // after every shaper
    pub config: &'a LintConfig,           // the spec's `lint`, resolved
    pub annotations: &'a [Annotation],    // every analyzer's
    pub tracks: &'a [TrackFacts],         // per track: its mark and channel mappings
    pub fields: &'a [FieldFacts],         // per mapped field: concept, polarity and its
                                          // source, the values (shared, not copied)
}
```

- **`LintConfig`** is a core type the compiler builds from the spec's `lint`. Each rule ID gets an effective level (`off`, `info`, `warning` or `error`): the spec's level if it sets one, else the rule's default level from the linter. It also holds the suppressions (rule, optional track, reason) and the `experimental` flag. Engines never see `sonarithm-spec`'s `Lint`.
- **Registration:** `registrar.linter(Arc<dyn Linter>)`. The compiler runs every linter after the last shaper, in registration order.
  - It **records no linter in the Score**: neither `header.shapers` nor any other field changes.
  - The `Score` is passed by shared reference, so a linter cannot change it.
  - Linters get their diagnostics through `cx` and nothing else.
- **`ShaperStage::Lint`** stays in the IR enum, so existing Scores still read. It is documented as unused, and no shaper registers at that stage.
- **Diagnostics:** area `SNR-LINT`, one code per rule (SNR-LINT-001 onwards, ECHOMETRIC's second code table in `xtask codes`).
  - Each carries its rule IDs, at the rule's effective level.
  - An off or suppressed rule is reported once per rule and scope as `info`, as RFC-0004 §4 says.
  - The INFER rules (SDR-26, SDR-28, SDR-39) are off unless `lint.experimental` is true or the spec names them, and each of their messages says the rule is experimental.
- **The move.**
  - NUMISONA's encoders stop emitting `SNR-ENG-012`, `021`, `049`, `051`, `052`, `053` and `054`, which stay registered as retired and are never reused. ECHOMETRIC's linter reports the same rules from the Score and the facts.
  - NUMISONA keeps computing everything that changes the Score (pace, polarity, timbre), so Scores do not change.
  - AUDAXIS's overlapping warnings (`SNR-ENG-100`, `101`, `102`, `104` and `105`, for A11Y-14 and SDR-17) stay where they are for now. Moving them is a follow-up issue, outside C05.

### Consequences

- Good: lint can see everything its rules need, and the Score and its hash stay exactly as they were.
- Good: one owner and one code per rule. `lint` levels and suppressions apply in one place.
- Good: engines still depend only on `sonarithm-core`.
- Bad: a second extension trait beside `Shaper`, and the facts types to keep in step with what the rules read. New rules may grow `TrackFacts` and `FieldFacts` (additive, `#[non_exhaustive]`).
- Bad: until the AUDAXIS follow-up, A11Y-14 and SDR-17 have diagnostics from two engines.
- Neutral: live mode (05 §6) runs the linter on the sliding window, as it would have run the shaper.

### Confirmation

C05-T07:
- per rule, a passing and a failing test named after the rule;
- tests for suppression and levels;
- an `xtask codes` check that the retired ENG codes stay registered;
- **every insta Score snapshot and golden record unchanged** by the move. Only the diagnostics change, in the CLI and compile-report snapshots, and each change is explained in the PR.

## Pros and cons of the options

### Option 1

- Good: no new trait.
- Bad: every shaper (quantize, loudness, spatial) gains inputs it does not use. Skipping lint in `header.shapers` would be a special case inside a general mechanism.

### Option 2

- Good: small.
- Bad: a stage reading facts from a side channel is an undocumented contract, and lint would still be a stage that is not recorded.

### Option 3

- Good: says what lint is: a read-only pass with the inputs it needs.
- Bad: the new trait and facts types (above).

## More information

- [ADR-0014](0014-capability-trait-signatures.md) (amended here: lint is a `Linter`, not a `Shaper`; the rest stands)
- [RFC-0004](../rfcs/0004-spec-v0.2.md) §4
- 05 §2 (the shaper order, updated with C05-T07)
- 07 ECHOMETRIC
- [F-084](../research-paper/findings-log.md) (SDR-21's threshold, TODO(verify), with hysteresis in ECHOMETRIC)
- [F-197](../research-paper/findings-log.md)

## Amendment (2026-12-06, C05-T07 as built; approved by the coordinator under the owner's delegation)

- **SDR-14 stays in NUMISONA for now.** Its flagged-concept warning (`SNR-ENG-021`) depends on the polarity after the listener's profile is applied, and on the concept table's listener votes. Both exist only inside NUMISONA, and the Score does not record them. A lint rule that approximated them would warn users whose profile already fixes the direction, so it would change behaviour, not just move it.
  - **Follow-up:** "lint: let encoders report resolved polarity facts so SDR-14 can move to the lint pass". It is to be filed as an issue when GitHub resumes (offline since 2026-12-06).
- **SDR-17 stays with AUDAXIS (`SNR-ENG-104`).** A static reference is a property of the spec's `context.reference`, which AUDAXIS reads. From the Score alone, a dynamic reference on a monotone series looks the same.
- **The move as built:**

  | Rule | Old code (retired) | New code |
  |---|---|---|
  | SDR-19 | `SNR-ENG-049` | `SNR-LINT-001` |
  | SDR-21 | `SNR-ENG-012` | `SNR-LINT-002` |
  | SDR-23 | `SNR-ENG-051` | `SNR-LINT-003` |
  | A11Y-14 (pan alone) | `SNR-ENG-052` | `SNR-LINT-004` |
  | SDR-27 | `SNR-ENG-053` | `SNR-LINT-005` |
  | A11Y-14, SDR-25 (timbres repeat) | `SNR-ENG-054` | `SNR-LINT-006` |

  `SNR-LINT-007` records a rule that is off or suppressed. Severities, meanings and when each fires are unchanged.
- **SDR-21's reversals:**
  - **By default:** they are still counted as NUMISONA counted them, as sign changes between successive non-zero steps (F-084).
  - **Hysteresis (`extrema`'s band, as the A06 phase review asked):** it runs only with `lint.experimental` and is INFER. The study's 0 to 3 reversals were designed trend reversals, not noise wiggles (F-110), which supports a band, but no evidence sets its size (rule 5). With it on, a small zigzag inside the band is not volatile, so the warning fires on fewer series.
- **Duplicates:** the lint pass does not repeat a pan-alone finding for a track AUDAXIS has already reported (`SNR-ENG-100` at the track).
- **Facts:**
  - They come from the bundle's primary table only, as the encoders read it. A rule over a secondary table would need facts from it: a gap, recorded here.
  - Values are built only for pitch fields (SDR-21), and labels only for timbre fields. Repeating timbres compares the categories the track plays with the timbres it plays.
- **Registration:** the facade registers ECHOMETRIC on every compile, so its linter runs; its analyzers still run only for the detectors a spec names.

## Amendment (2026-12-27, C05-T08 and issue #500; approved by the coordinator under the owner's delegation)

- **AUDAXIS's warnings moved.** This replaces "SDR-17 stays with AUDAXIS (`SNR-ENG-104`)" and the "Duplicates" point of the amendment of 2026-12-06.

  | Rule | Old code (retired) | New code |
  |---|---|---|
  | A11Y-14 (only pan varies along a track) | `SNR-ENG-100` | `SNR-LINT-004` |
  | A11Y-14 (only timbre varies) | `SNR-ENG-101` | `SNR-LINT-011` |
  | A11Y-14, SDR-08 (pitches outside 65 to 1480 Hz) | `SNR-ENG-102` | `SNR-LINT-012` |
  | SDR-17 (static reference) | `SNR-ENG-104` | `SNR-LINT-013` |

  - Severities and meanings are unchanged. A track along which only pan varies has one finding, in place of the one about its field.
  - **One new fact:** `LintInput::static_reference`, the value of a `static-value` reference. From the Score alone, a dynamic reference on a series that only rises looks the same.
  - **They now appear in every compile.** AUDAXIS is registered only by the app, `sonarithm lint` and `sonarithm query`; the lint pass runs always. So `render`, `play`, `inspect`, `quick` and the Python package also report them, and `--deny-warnings` can refuse a spec it accepted before. `lint.rules` and `lint.suppress` now apply to them, which they did not before.
- **`SNR-ENG-105` stays in AUDAXIS** ("reference tone left out"). It is no judgement of a design: AUDAXIS could not build what the spec asked for, and only it knows why, as `SNR-ENG-106` does for ticks. In the lint pass, turning SDR-17 off would hide that the reference is missing.
- **The experimental rules (C05-T08),** all as information, off unless the spec asks for them, and each message says that the rule is experimental:

  | Rule | Code | Reported when |
  |---|---|---|
  | SDR-26 | `SNR-LINT-008` | more than 4 data tracks play at the same time, from the first onset to the last end of each |
  | SDR-28 | `SNR-LINT-009` | the tones of two data tracks are within 1 ERB of each other at some time; the share of the time is given. Context tracks do not count: the reference tone meets the data on purpose |
  | SDR-39 | `SNR-LINT-010` | the Score plays longer than 45 minutes. That is the project's own proposal (sound-design §11), not a measured limit (INFER, F-016). Two figures are given and not judged: the share of the time with two data tones within 1 ERB, and with a data tone brighter than 0.5. They are read from the Score, not from the audio; the Fastl and Zwicker models are not built |

  - An experimental rule that the spec does not name is not reported as off: only a rule the spec turns off is.
