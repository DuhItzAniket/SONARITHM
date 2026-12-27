---
status: accepted
date: 2026-11-26
decision-makers: ["coordinator session, under @DuhItzAniket's delegation"]
consulted: ["ECHOMETRIC session (C05 phase plan, D1)"]
---

# 0031 · ECHOMETRIC numerics: detectors on libm, statrs and augurs as test references

## Context and problem statement

C05-T01 to T03 add ECHOMETRIC's detectors: extrema, outliers, change points, periodicity and trend segments (07 ECHOMETRIC). The implementation plan says they run "through augurs and statrs", as notes/04 §7 recommended. Two facts rule that out for the shipped code:

- **Determinism.** Detector output becomes annotations. Annotations become NavTree insight nodes, insight markers and cues in the Score ([RFC-0009](../rfcs/0009-echometric-insights-in-the-score.md)), and the facts behind descriptions and query answers. [ADR-0013](0013-determinism-and-provenance.md) §1 requires the same Score for the same spec and data on every platform. The std float functions (`ln`, `exp`, `powf`, and the rest) can differ in the last bits between platforms. A function sampled with them gave three different Scores on Linux, macOS and Windows ([F-204](../research-paper/findings-log.md)). statrs and augurs compute with the std functions (to be confirmed by reading their sources in C05-T01). One last-bit difference near a threshold adds or drops an insight.
- **MSRV and wasm.** statrs 0.19.1 declares Rust 1.89. Engine crates build at the core MSRV, 1.88, and for `wasm32-unknown-unknown` (02 §2, AGENTS rule 4). The CI `msrv` job checks every crate's targets, tests included, at its own `rust-version`. augurs declares no MSRV, and its wasm status is not verified (notes/04 §7).

## Decision drivers

- ADR-0013 §1 and F-204: the same insights on every platform.
- The core MSRV (1.88) and the wasm32 build of engine crates.
- Detector results checked against established implementations, not only against our own reading of the algorithms.
- Licences: MIT and Apache-2.0 only, dev-dependencies included (`cargo deny` checks them).

## Considered options

1. **augurs and statrs in the detectors**, as the plan wrote: raise ECHOMETRIC's `rust-version` to 1.89 and accept platform-dependent last bits.
2. **Port the few needed routines from statrs and augurs to `libm`** inside ECHOMETRIC.
3. **ECHOMETRIC's own detectors on `libm`**, with statrs and augurs only as test references, in a separate test crate.

## Decision outcome

Chosen: **option 3** (coordinator under the owner's delegation, 2026-11-26).

ECHOMETRIC's detectors use IEEE arithmetic (`+ − × ÷`, `sqrt`, `abs`), `libm` and `sonarithm_core::math` only. Sums and sorts run in row order, and there is no parallel reduction, so the order of operations is fixed. The crate's `clippy.toml` bans the std float functions, as CURVASONA's does (C03 canary, [#488](https://github.com/DuhItzAniket/SONARITHM/pull/488)). The algorithms:

| Detector | Method | Parameters (recorded in each annotation, RFC-0009 §2) |
|---|---|---|
| `extrema` | Global minimum and maximum, plus local extrema between reversals | the hysteresis band (shared with `trend-segments`) |
| `outliers` | Robust z-score (Iglewicz & Hoaglin 1993) of the residuals from the moving medians of two windows (F-205, F-320), in units of the larger of their median absolute deviation and the usual smaller step | the threshold (3.5); the windows (21 and 9); the step in the scale; the pile of 10 % |
| `changepoints` | PELT (Killick et al. 2012) with an L2 (mean-shift) cost | the penalty; the minimum segment length |
| `periodicity` | The peak of the normalized autocorrelation over candidate lags | the minimum correlation; the lag range |
| `trend-segments` | Monotonic runs between reversals that exceed a hysteresis band of the value range, which gives SDR-21's reversal count | the band, as a fraction of the range |

No design rule sets these thresholds, so every one is **INFER**:

- flagged as experimental in 07 and in every annotation's parameters;
- listed in the design-rules change log, like SDR-43 and SDR-44;
- recorded as a finding in C05-T01.

They change only through design-rules change control.

**Test references.** statrs (0.19.1, MIT) and the augurs crates for outliers, change points and seasonality (MIT OR Apache-2.0) are dev-dependencies of a new, unpublished test crate, `crates/engines/sonarithm-echometric/reference`. It declares `rust-version = "1.89"` and `publish = false`, so the MSRV job checks it at 1.89 and ECHOMETRIC itself stays at 1.88. It runs ECHOMETRIC's detectors and the reference implementations on the A08 generators' series, and checks agreement within a stated tolerance:

- extrema and outliers: the same rows;
- change points: within the minimum segment length;
- periodicity: the same lag.

The references never run in the compile path. C05-T01 confirms their licences, and those of every crate they pull in, with `cargo deny check`.

### Consequences

- Good: the same insights, Scores and descriptions on every platform. The `disallowed-methods` canary catches a regression.
- Good: ECHOMETRIC stays at the core MSRV and builds for wasm32. No new runtime dependency.
- Good: the reference tests compare against established implementations.
- Bad: about five short algorithms to maintain, and bugs of our own. The reference tests and the precision and recall tests on labelled sets (C05-T02, T03) are the guard.
- Neutral: augurs' forecasting and MSTL features are not available to the detectors. If a later detector needs them, it needs a deterministic port or a new ADR.

### Confirmation

- C05-T01:
  - the canary test under `tests/disallowed_methods.rs`;
  - `cargo deny check` over the workspace, the reference crate included;
  - a determinism property test (byte-identical annotations across runs).
- C05-T02 and T03: precision and recall per detector on the labelled generators (the C05 exit criterion), and the reference crate's agreement tests.

## Pros and cons of the options

### Option 1

- Good: least code.
- Bad: platform-dependent insights (F-204's failure again), and the 1.89 MSRV in an engine crate, against the core MSRV (02 §2).

### Option 2

- Good: deterministic.
- Bad: a port carries statrs' and augurs' structure without their tests. The licence obligation (keep the copyright notice) applies to every ported file.

### Option 3

- Good: deterministic, at the core MSRV, and checked against the originals.
- Bad: own code to maintain (above).

## More information

- [ADR-0013](0013-determinism-and-provenance.md) §1
- [F-204](../research-paper/findings-log.md)
- notes/04 §7 (statrs Adopt, augurs Trial, anomaly_detection Avoid)
- [supply chain](../engineering/supply-chain-and-licensing.md): anomaly_detection stays banned (`deny.toml`)
- implementation plan C05-T01 to T03, whose "through augurs and statrs" this ADR replaces

Revisit if statrs or augurs gains a `libm` mode or a deterministic build option.

**Amendment (2026-11-26, C05-T02).** The outlier method's table row now reads the robust z-score of residuals from a 21-value moving median, not of the raw values. A robust z over the whole series missed spikes on GEN-011's periodic base (recall 0.66), and one inside each window called noise an outlier (precision 0.87); the residual form gave precision 0.96 and recall 1.0 ([F-205](../research-paper/findings-log.md)). The method is still a robust z-score on `libm` arithmetic, with statrs as its reference.

**Amendment (2026-11-28, #506 review).** On the outlier detector's fallback path (a zero MAD), a value must also be at least `FALLBACK_SEPARATION` = 3 times the largest other residual, so sparse counts and integer readings that rarely change no longer flood with outliers. The factor is INFER, and annotations record it as `fallbackSeparation` ([F-208](../research-paper/findings-log.md)). The normal path is unchanged. Also from that review: an annotation's confidence is now the lowest among the rows it covers (AGENTS rule 7), and `extrema` no longer lists a global extreme a second time as a local one.

**Amendment (2026-11-28, C05 batch: #507 and the #506 review's findings 4 to 6).**
- **`extrema`'s band:** it is 10 % of the robust range, the 5th to 95th percentile (INFER, [F-209](../research-paper/findings-log.md)), so one spike no longer hides every reversal.
- **The outliers' ends:** they stay unjudged by default. Theil–Sen end lines (`endFit` `theil-sen`, experimental) found every end spike, but raised false alarms at ordinary ends to about seven times the interior's rate ([F-207](../research-paper/findings-log.md)).
- **Confidence:** an estimate without a stated confidence counts as 0 in an annotation's confidence (SDR-43's rule).

**Amendment (2026-11-28, #520 review).**
- **`periodicity`:** removes a least-squares line before its autocorrelation (`detrended-autocorrelation`), so a noisy trend is not called periodic ([F-260](../research-paper/findings-log.md)).
- **`trend-segments`:** its labels use the robust range, as its turns do.
- **`changepoints`:** takes the series' smallest step as the noise when the differences' MAD is 0 (INFER), and centres the values before its prefix sums.

**Amendment (2026-12-06, #520 re-check).** `changepoints` removes a straight trend before PELT. Its slope is chosen by PELT's own penalised cost among no slope, the least-squares line and the slope pooled within the segments (INFER: at most 8 passes), so a ramp is no longer cut into a staircase while a step is never tilted ([F-261](../research-paper/findings-log.md)).

**Amendment (2026-12-27, C05, F-320; approved by the coordinator under the owner's delegation).** `outliers` has a new scale, and an alarm is stricter than the detector. In smooth data the old scale was sometimes almost 0: where data rise or fall steadily, the median of a window is the value in its middle, so the residual is 0. With nearly half of the residuals 0, every bend of a curve was an outlier, and a live wave gave thousands of false ones an hour.

- **The scale is the larger of two:** the residuals' median absolute deviation, as before, and the usual step: the median of each value's smaller step to its two neighbours, divided by 0.5484, so that it is the standard deviation for normal noise too (simulated with 40 million values). The step is not small on a slope. It is the smaller of the two steps because a spike makes two large steps but mostly only one value whose smaller step is large; a median of all steps missed a spike among 5 values. INFER.
- **Two windows.** A value must be far from the median of its window of 21 and from that of one of 9, and the nearer of the two counts. Otherwise the values beside the place where a counter starts again are outliers. 9 is the narrowest window whose median an event of 4 values does not move. INFER.
- **Rounded readings.** When two readings are the same, both medians of the scale are taken from the mid-distribution (Ma, Genton & Parzen 2011, *Annals of the Institute of Statistical Mathematics* 63(2):227–243, [doi:10.1007/s10463-008-0215-z](https://doi.org/10.1007/s10463-008-0215-z)), and a reading counts by the nearest value that rounds to it. Series with 10 % or more of their readings at the lowest or the highest value, such as counts near 0, are left out of this (INFER).
- **When the scale is 0** the rule of F-208 stays as it was. The threshold stays 3.5. The first and the last value are still not judged.
- **A configured alarm needs 5** (`ALARM_ROBUST_Z` in SONOTRACE, INFER). An outlier between 3.5 and 5 is an insight with its calm cue, `E-STREAM` or `E-LANDMARK`, and no alarm. It depends on the window's data alone, so the same data give the same Score (ADR-0013).
- **Known weakness of this filter:** Pearson, Neuvo, Astola & Gabbouj (2016), "Generalized Hampel filters", *EURASIP Journal on Advances in Signal Processing*, [doi:10.1186/s13634-016-0383-6](https://doi.org/10.1186/s13634-016-0383-6), call a scale of 0 when more than half of a window's values are the same its "implosion". Only extracts from a web search were read. TODO(verify): the paper itself, and whether it has a remedy like the step.
- **Tried and dropped after a review:** no alarm for a row that was already judged in an earlier window (it lost true alarms of a sensor that has no value in every row, and every second spike on a still line that was less than three times the first), and up to 4 neighbours as one event on still data (20.0 to 20.1 for two rows was a strong alarm).

False outliers an hour, in windows of 30 s at 5 rows a second, judged once a second, over two hours of data without any outlier. The last column is what would be an alarm:

| Data | Before | Now, from 3.5 | From 5 |
|---|---|---|---|
| Wave of 20, period 10 s, noise 1 | 3,954 | 0 | 0 |
| Wave of 20, period 20 s, noise 1 | 5,695 | 16 | 0 |
| Ramp of 1 a row, noise 1 | 7,842 | 11 | 0 |
| Plain noise | 162 | 54 | 0 |
| Noise with heavy tails (t, 3 degrees) | 934 | 558 | 219 |
| Rounded noise 1 / 2 | 12 / 280 | 6 / 9 | 0 / 0 |
| Counts, mean 1 / 3 | 54 / 147 | 39 / 41 | 5 / 2 |
| Random walk | 664 | 67 | 2 |
| Levels that change every 20 s, noise 1 | 195 | 68 | 1 |
| Counter of 1 a row that starts again | 0 | 0 | 0 |
| Counter that starts again every 16 s, noise 1 / 0.2 | 8,057 / 0 | 445 / 0 | 118 / 0 |
| Counter to 500, steps of a Poisson count, mean 1 / 3 | 0 / 0 | 20 / 127 | 12 / 20 |
| Counter to 500, steps from 0 to 10 | 0 | 451 | 154 |
| Still, with a wave for 40 % of the time | 4,980 | 1,161 | 1,143 |

One series of 200 readings (400 seeds a row), and short tables (200 seeds):

| Data | Before | Now |
|---|---|---|
| Rounded noise 1 / 2: series with a false outlier | 0 % / 73 % | 2 % / 2 % |
| Counts, mean 1 / 3: series with a false outlier | 2 % / 61 % | 1 % / 12 % |
| Not rounded: series with a false outlier | 27 % | 10 % |
| Rounded noise 1 / 2: 4 standard deviations for 3 values, one or more named | 17 % / 95 % | 36 % / 48 % |
| Rounded noise 1 / 2: 6 for 3 values | 92 % / 100 % | 95 % / 97 % |
| Rounded noise 0.5: 6 for 3 values | 0 % | 0 % |
| Not rounded: one value 4 away | 67 % | 48 % |
| One spike among 5 values / three among 12: all found and no other | 96 % / 82 % | 100 % / 100 % |
| GEN-011: precision / recall | 0.958 / 1.000 | 0.996 / 0.998 |

**What it costs, and known limits:**

- **Small outliers.** One value 4 standard deviations away is found less often, as the table shows. A spike of 6 in plain noise is named within 3 s in 95 to 98 % of cases (100 % before) and is an alarm in about 75 % (77 % of 120 made spikes, 73 % of 1,200 in the second review); one of 10 practically always.
- **Small spikes where the values move much from row to row.** A spike must be higher than about 6 usual steps to be an outlier, and than about 9 to be an alarm: on steep slopes, and also where values go up and down in turn, such as day and night or two sensors in one column. Among values that are 18 and 24 in turn, 60 is no outlier and 79 is the lowest alarm.
- **Several spikes in a short table.** Two spikes that are not neighbours among 6 values, or three among 8 to 10, are mostly not found, whatever their size (they were before): the ends and the values between the spikes have large steps too. One large spike among 5 or more values, and two among 9 or more, are found. Three among 12, as in the table above, are found when they are not close together.
- **Short events on still or coarsely rounded data.** When most values are the same, only a single row that differs is an outlier. A change of 2 to 4 rows is none, whatever its size, as before (F-208): the numbers cannot tell a thermometer that shows 20.1 for two rows from a burst.
- **A second spike on a still line** is an outlier at once only when it is at least three times as high as the first. Otherwise it is found when the first has left the window, up to 30 s later, and its alarm is said late. The detector could know what was announced before, but then the same data would give another Score (ADR-0013).
- **Counters of events and others with uneven steps** that start again: with steps from 0 to 10 about 154 false alarms an hour, near most of the restarts; a count of events with a mean of 1 or 3 a row has 12 to 24.
- **Data that are still and then burst** give false alarms, about 1,100 an hour in the made series: the scale is that of the still part. Noise with heavy tails gives about 200.
- **Still data in very short windows.** When most of at most 6 values are the same, a spike has a score of at most 4.8, whatever its size, and is an outlier but no alarm. In the usual window of 30 s that is a sensor with a value every 6 s or slower.
- **Late alarms.** The score of a value changes while the window moves on. A spike near the threshold can be heard as the calm cue first and be said as an alarm later, without its earcon: of 1,200 made spikes of 6 standard deviations in plain noise, 13 % had their first alarm more than 3 s after they came, half of them after more than 11 s (second review; 0.4 % before).
- **Seismograms.** In the gallery's two the detector would now name 28 of 72,000 samples (Kermadec) and 31 of 12,000 (Petrinja), none before: they are the onset of the waves after quieter ground, which is what it should name there. No published spec uses it on them.
