# Findings log

> **Status:** Baseline v1 (2026-10-18). **Owner:** Research lead.
> **Related:** [track README](README.md) · [hypotheses](hypotheses.md) · [design rules](../research/design-rules.md) · [research report](../research/research-report.md) · [references.bib](../research/references.bib)

This log is **append-only**. Add new entries at the end of the right section with the next free ID. Never delete or renumber an entry, and never rewrite its statement. The only permitted edits to an existing entry are its `Status` and `Papers` fields, and a "Superseded by" pointer. To correct a finding, log a new one that supersedes it.

## How to write an entry

Copy this template. Keep the statement to one or two sentences that someone could cite. Put numbers, sample sizes and caveats in the statement or the evidence, not in prose elsewhere.

```markdown
### F-### · <short title in sentence case>

- **Date:** YYYY-MM-DD · **Phase:** <roadmap phase, e.g. A05> · **Type:** literature | engineering | perceptual | user-study | benchmark | accessibility · **Status:** new
- **Statement:** <one or two citable sentences, with numbers and sample sizes>
- **Evidence:** <source with author, year, DOI/URL; or spec hash, render manifest, benchmark row, EXP-ID, PR, commit>
- **Evidence level / confidence:** <EV-A | EV-B | EV-C | EV-D | EV-L | EV-Lp> / <Strong | Moderate | Weak | Expert-opinion>
- **Affects:** <SDR-## / A11Y-## rules, ADR-####, H-## hypotheses, CL-## claims>
- **Papers:** <P## list, or "none yet">
- **Superseded by:** <F-###, only if status is superseded>
```

| Field | Rule |
|---|---|
| Type | `literature` (a published source), `engineering` (an implementation fact or decision), `perceptual` (a listening observation or result), `user-study` (a result from an `EXP-###`), `benchmark` (a measured metric; also add a [benchmarks-log](benchmarks-log.md) row), `accessibility` (screen reader, braille or conformance behaviour). |
| Status | `new` (not yet triaged) → `triaged` (outcome recorded) → `used-in-paper` (cited in a submitted paper). `superseded` when a later finding replaces it. |
| Evidence levels | Defined in the [track README](README.md#evidence-levels). |

---

## Background (kickoff research)

These entries record the kickoff research of 2026-10-18 as citable findings. All are `literature`. They were triaged into the [design rules](../research/design-rules.md) and the [hypotheses](hypotheses.md) at baseline. Re-verify any landscape or "no study exists" statement before quoting it in a paper, because such statements age.

### F-001 · No maintained native cross-platform sonification engine exists

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** As of October 2026, no actively maintained, native, cross-platform sonification application or engine exists. The maintained tools are web libraries (MAIDR, Chart2Music, Highcharts, Erie, Umwelt) and Python notebooks (STRAUSS). Desktop tools last moved in December 2014 (Sonification Sandbox), 2018 (xSonify) and January 2024 (SonoUno desktop), and Rust projects have 0–4 GitHub stars. No surveyed tool combines screen-reader-grade navigation, a declarative mapping specification, live streaming and reproducible offline audio/MIDI export.
- **Evidence:** [notes/01 §1 and §3](../research/notes/01-tools-landscape.md); [research report, opening sections](../research/research-report.md). Repository status checked against the GitHub API on 2026-10-18.
- **Evidence level / confidence:** EV-L (landscape survey) / Moderate (a snapshot that ages)
- **Affects:** CL-01; positioning in all system papers
- **Papers:** P01, P02, P05

### F-002 · Only 6.1% of published mappings were evaluated

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** Of 495 mapping occurrences in 179 publications from 60 projects, only 30 (6.1%) carried any assessment, and only 7 of 60 projects assessed at least one mapping.
- **Evidence:** Dubus & Bresin (2013), *PLoS ONE* 8(12):e82491, [doi:10.1371/journal.pone.0082491](https://doi.org/10.1371/journal.pone.0082491) (`dubus2013systematic`)
- **Evidence level / confidence:** EV-L / Strong
- **Affects:** SDR-40, SDR-42; CL-05; motivation for H-01..H-12
- **Papers:** P01, P03, P05

### F-003 · A dynamic y-axis reference tone cut point-estimation error from 18.09 to 12.14

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** In a study of 160 listeners estimating dollar values, a dynamic y-axis reference tone (maximum while values rose, minimum while they fell, in a distinct timbre) cut RMS error from 18.09 (no y-context) to 12.14. A static reference at the opening value (RMS 17.46) did not help significantly. Ten-millisecond x-axis clicks aided time calibration (RMS ≈ 14.63 with clicks) but did not help with continuous stimuli. Context and training effects were "comparable, but not additive".
- **Evidence:** Smith & Walker (2005), *Applied Cognitive Psychology* 19(8):1065–1087, [doi:10.1002/acp.1146](https://doi.org/10.1002/acp.1146) (`smith2005effects`); [notes/02 §2g](../research/notes/02-theory-perception.md)
- **Evidence level / confidence:** EV-L / Moderate (one study, sighted undergraduates)
- **Affects:** SDR-16, SDR-17, SDR-37; H-01, H-10; CL-04
- **Papers:** P01 (replication gallery), P03

### F-004 · A 400–1400 Hz range performed as well as 65–1480 Hz

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** On line-chart tasks, a narrow 400–1400 Hz pitch range performed as well as a wide 65–1480 Hz range (three groups of 16, n = 48). Basic amplitude compensation on the wide range had no significant effect on performance or perceived difficulty.
- **Evidence:** Fitzpatrick & Neff (2023), *ICAD 2023*, [doi:10.21785/icad2023.1904](https://doi.org/10.21785/icad2023.1904) (`fitzpatrick2023frequency`)
- **Evidence level / confidence:** EV-L / Moderate (one study, n = 48)
- **Affects:** SDR-08, SDR-24; H-03
- **Papers:** P03

### F-005 · Screen-reader users were 61% less accurate and spent 211% more time on online charts

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** In a controlled study of 36 screen-reader and 36 non-screen-reader users, screen-reader users extracted information 61.48% less accurately (34% vs 87% correct) and spent 210.96% more time. A third of 27 sampled visualizations could not be found by screen readers at all. Accuracy depended on the library: Google Charts 73%, D3 17%, ChartJS 11%.
- **Evidence:** Sharif et al. (2021), *ASSETS '21*, [doi:10.1145/3441852.3471202](https://doi.org/10.1145/3441852.3471202) (`sharif2021understanding`); [notes/03 §1](../research/notes/03-accessibility-hci.md)
- **Evidence level / confidence:** EV-L / Strong
- **Affects:** A11Y-01, A11Y-03, A11Y-09; CL-07
- **Papers:** P05, P08

### F-006 · ML line-chart extraction still scores about 18–39 RMS-F1 for most models

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** On the 2026 WB-ChartExtract benchmark (a preprint), single-pass line-chart RMS-F1 was 87.68 for Gemini 2.5 Pro, 38.53 for GPT-5.1, 28.10 for Llama 4 Scout and 18.32 for TinyChart, which scores 95.20 on ChartQA tables. On real epidemic curves (EpiCurveBench, a preprint), the best model reached 52.3% ECS against 90.9% agreement between careful human annotators.
- **Evidence:** [arXiv 2605.27298](https://arxiv.org/abs/2605.27298) (`berkane2026wbchartextract`); [arXiv 2605.27195](https://arxiv.org/abs/2605.27195) (`epicurvebench2026`); [notes/06 §3](../research/notes/06-chart-extraction-ai.md)
- **Evidence level / confidence:** EV-Lp / Moderate (preprints; the Gemini lead comes from a single source)
- **Affects:** Architecture principle P6 (exact before estimated); PLOTSONA provenance classes; H-06; CL-08
- **Papers:** P05, P08

### F-007 · Erie is the only declarative sonification grammar, and it lacks interaction, streaming and export

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** Erie is the only declarative sonification grammar found. It compiles to Web Audio and Web Speech, lists interactive sonification, streaming and other audio environments as future work, supports "a minimum set of data transform types", and documents no audio export.
- **Evidence:** Kim, Kim & Hullman (2024), *CHI '24*, [doi:10.1145/3613904.3642442](https://doi.org/10.1145/3613904.3642442) (`kim2024erie`); [notes/01 §3](../research/notes/01-tools-landscape.md); [notes/02 §6](../research/notes/02-theory-perception.md)
- **Evidence level / confidence:** EV-L / Strong
- **Affects:** SDR-04, SDR-05; CL-03
- **Papers:** P01, P02, P05

### F-008 · No polarity data exist for graph concepts, and no BLV study of network sonification was found

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** No published magnitude-estimation (polarity or scaling) data were found for graph concepts such as node degree, centrality, edge weight or path length, and no blind-user evaluation of node-link or network sonification was found. Data Navigator's node-edge navigation model is the closest validated analogue.
- **Evidence:** [notes/02 §7, Inferences](../research/notes/02-theory-perception.md); [notes/03 §2, Gaps](../research/notes/03-accessibility-hci.md); [research report](../research/research-report.md), section "Blind users want an overview, then control, then the data itself"; `elavsky2023datanavigator`
- **Evidence level / confidence:** EV-L (absence of evidence in a structured search) / Moderate
- **Affects:** SDR-33, SDR-41; H-05; CL-09, CL-16, CL-17
- **Papers:** P04

### F-009 · No peer-reviewed evaluation of LLM-suggested sonification mappings exists

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** No peer-reviewed controlled evaluation of LLM-generated sonification mappings was found for 2023–2026. AI's "application in sonification remains limited".
- **Evidence:** Hommel & Hermann (2025), *ICAD 2025*, [doi:10.21785/icad2025.037](https://doi.org/10.21785/icad2025.037) (`hommel2025ai`); [notes/02 §6, Gaps](../research/notes/02-theory-perception.md); [notes/06 §7, Gaps](../research/notes/06-chart-extraction-ai.md)
- **Evidence level / confidence:** EV-L (absence of evidence) / Moderate
- **Affects:** H-07; CL-10
- **Papers:** P06

### F-010 · Detection by ear depends on signal-to-noise ratio, and expert visual skill did not transfer

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** With 192 participants counting transit-like signals in light curves, experts and non-experts reached 85–100% correct with sonification at SNR 30–100. At SNR 7–10, experts did about 2–3× better with visuals but no better than non-experts with sonification. At SNR 3–5, performance with sonification was at chance.
- **Evidence:** Tucker Brown, Harrison, Zanella & Trayford (2022), *MNRAS* 516(4):5674–5683, [doi:10.1093/mnras/stac2590](https://doi.org/10.1093/mnras/stac2590) (`tuckerbrown2022evaluating`)
- **Evidence level / confidence:** EV-L / Moderate
- **Affects:** CL-16 (tagline discipline); SDR-37; GEN-003
- **Papers:** P03, P05

### F-011 · Polarity is concept- and population-specific, and designer intuition misleads

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** Pitch polarities differ by data concept (positive/none/negative counts: velocity 18/1/0, mass 2/0/17, size 9/0/10, number of dollars 9/2/8; n = 19 per block). Sighted listeners used an abstract "higher means more" model for dollars, while visually impaired listeners leaned negative. In a process-control task the "Bad" mapping ensemble produced the fastest performance and the "Intuitive" one was among the poorest.
- **Evidence:** Walker (2007), [doi:10.1002/acp.1291](https://doi.org/10.1002/acp.1291) (`walker2007consistency`); Walker & Mauney (2010), [doi:10.1145/1714458.1714459](https://doi.org/10.1145/1714458.1714459) (`walker2010universal`); Walker & Kramer (2005), [doi:10.1145/1101530.1101534](https://doi.org/10.1145/1101530.1101534) (`walker2005mappings`)
- **Evidence level / confidence:** EV-L / Moderate (mostly US undergraduates; small BLV samples)
- **Affects:** SDR-12..SDR-15, SDR-41; H-05, H-07
- **Papers:** P04, P06

### F-012 · Data density up to 8 points per second has only a small effect; nothing is known above that

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** Density from 1 to 8 points per second had "a small, but significant, effect" on point-estimation error, while the number of trend reversals had large effects. No study measured discrete-event limits for auditory graphs above 8 points per second. Metrical grouping has a floor of about 100 ms between onsets, so the ~10 events/s switch in SDR-20 is an untested inference.
- **Evidence:** Nees & Walker (2008), [doi:10.1145/1402236.1402237](https://doi.org/10.1145/1402236.1402237) (`nees2008density`); London (2012), [doi:10.1093/acprof:oso/9780199744374.001.0001](https://doi.org/10.1093/acprof:oso/9780199744374.001.0001) (`london2012hearing`)
- **Evidence level / confidence:** EV-L / Moderate (density); Weak (the switch threshold)
- **Affects:** SDR-19, SDR-20, SDR-21; H-02; GEN-001
- **Papers:** P03

### F-013 · About 20 minutes of training can halve point-estimation error

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** superseded
- **Statement:** "A brief training period (around 20 min) can reduce performance error by 50% on a point estimation sonification task."
- **Evidence:** Walker & Nees (2011), *The Sonification Handbook* ch. 2, citing Walker & Nees (2005b), [URL](https://sonification.de/handbook/chapters/chapter2/) (`walker2011theory`)
- **Evidence level / confidence:** EV-L (secondary citation of the 2005b study) / Moderate
- **Affects:** SDR-37, A11Y-30; H-10
- **Papers:** P05
- **Superseded by:** F-373 (the study itself says which training helped, and whom it tested)

### F-014 · Continuous soundscapes support peripheral monitoring, on thin evidence

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** In a within-subjects study (n = 18), a continuous forest soundscape gave higher process-monitoring performance than visual-only or visual-plus-alert conditions, without significantly impairing the primary arithmetic task. SoNSTAR raised situational awareness with lower NASA-TLX workload than visual techniques. No independent replication of the 2016 study was found.
- **Evidence:** Hildebrandt, Hermann & Rinderle-Ma (2016), [doi:10.1016/j.ijhcs.2016.06.002](https://doi.org/10.1016/j.ijhcs.2016.06.002) (`hildebrandt2016continuous`); Debashi & Vickers (2018), [doi:10.1371/journal.pone.0195948](https://doi.org/10.1371/journal.pone.0195948) (`debashi2018sonification`); [notes/03 §5, Gaps](../research/notes/03-accessibility-hci.md)
- **Evidence level / confidence:** EV-L / Moderate (single main study)
- **Affects:** SDR-35; H-09
- **Papers:** P05

### F-015 · No empirical limit on concurrent data streams is known

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** Identification of concurrent earcons falls as their number grows, and timbre and onset differences only partly restore it. No empirical upper bound on concurrent streams in data sonification (as opposed to earcons) was found, so the 3–4 stream cap in SDR-26 is an inference.
- **Evidence:** McGookin & Brewster (2004), [doi:10.1145/1024083.1024087](https://doi.org/10.1145/1024083.1024087) (`mcgookin2004understanding`); [notes/02 §7, Gaps](../research/notes/02-theory-perception.md)
- **Evidence level / confidence:** EV-L / Moderate (earcons); Weak (the cap)
- **Affects:** SDR-26; H-04
- **Papers:** P03 (extension)

### F-016 · Critical-band spacing and comfort budgets lack validated thresholds

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** The rule to keep simultaneous tones more than about one critical band apart is extrapolated from pure-tone consonance data (Plomp & Levelt 1965, not re-read in full during the kickoff). No validated psychoacoustic comfort thresholds for long sonification sessions and no longitudinal listener-fatigue study were found.
- **Evidence:** `plomp1965tonal`, `glasberg1990derivation`, `fastl2007psychoacoustics`; [notes/02 §2d, §3 Gaps, §7 Gaps](../research/notes/02-theory-perception.md)
- **Evidence level / confidence:** EV-L (absence of evidence) / Weak
- **Affects:** SDR-28, SDR-39; H-11, H-12
- **Papers:** P03 (extension)

### F-017 · BLV study norms: about 13 participants, remote on own AT, paid $50–250 per session

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** The median sample size for disabled or older participant groups in 506 accessibility papers (2010–2019) was 13. Leading BLV studies ran remotely on participants' own assistive technology and paid $50 for 90 minutes (Zong et al. 2022) to $250 for 3 hours (Umwelt 2024). Gamified remote evaluation of sonification gave results comparable to the lab.
- **Evidence:** `mack2021accessibility` ([arXiv 2101.04271](https://arxiv.org/abs/2101.04271)); `zong2022rich`; `zong2024umwelt`; Ziemer (2024), [doi:10.21785/icad2024.007](https://doi.org/10.21785/icad2024.007) (`ziemer2024curat`); [notes/03 §6](../research/notes/03-accessibility-hci.md)
- **Evidence level / confidence:** EV-L / Moderate
- **Affects:** A11Y-34, SDR-42; all user-study protocols
- **Papers:** P03, P04, P05, P08

### F-018 · Interference between screen-reader speech and sonification is unmeasured

- **Date:** 2026-10-18 · **Phase:** Kickoff · **Type:** literature · **Status:** triaged
- **Statement:** No study was found that quantifies how screen-reader speech and concurrent sonification interfere with comprehension. A11Y-20's sequencing and ~20 dB separation rest on WCAG 1.4.7 guidance and Chart Reader's design, not on measurement.
- **Evidence:** [notes/03 §4, Gaps](../research/notes/03-accessibility-hci.md); [research report, "Publishable research sits in the field's admitted gaps"](../research/research-report.md#publishable-research-sits-in-the-fields-admitted-gaps)
- **Evidence level / confidence:** EV-L (absence of evidence) / Moderate
- **Affects:** A11Y-20; candidate hypothesis (not yet assigned; triage at B03)
- **Papers:** none yet

---

## Implementation findings

<!--
Append implementation findings below this comment, starting at F-019.
Use the template above. One entry per finding; link the PR, commit, render
manifest, benchmark row or EXP-### that carries the evidence. Set Status to
"new"; the research lead changes it at weekly triage.
-->

<!--
A02 (spikes) uses F-030 to F-049 so that it can append in parallel with A03, which
continues at F-021. IDs F-021 to F-029 belong to A03 entries.
A04 (data layer) uses F-070 to F-079.
Cross-phase build and repository infrastructure (the coordinator) uses F-090 to F-099.
A06 (NUMISONA) uses F-080 to F-089.
A08 (research instrumentation) uses F-110 to F-119.
A07 (CLI, Python package, first release) uses F-100 to F-109.
A05 (render engine, audio backends, export) uses F-050 to F-069.
-->

### F-019 · serde_json's default float parser can be one ULP off, which breaks full-precision round trips

- **Date:** 2026-10-19 · **Phase:** A03 · **Type:** engineering · **Status:** new
- **Statement:** With default features, `serde_json` 1.0 parsed `45.10693334729107` (written by its own shortest round-trip formatter) back as `45.106933347291076`, one ULP away, so a Score serialized and re-read was no longer byte-identical. Enabling the `float_roundtrip` feature (correct parsing at about twice the parse cost) fixed it; the A03 property test `canonical_form_round_trips_byte_for_byte` now guards it.
- **Evidence:** A03-T03 PR (proptest case committed in `crates/sonarithm-core/proptest-regressions/score/tests.txt`); serde_json feature documentation.
- **Evidence level / confidence:** EV-C / Strong (reproducible with the committed regression seed)
- **Affects:** ADR-0013, H-08 (cross-platform byte identity also needs exact parsing, not only exact formatting and `libm`)
- **Papers:** P07 (engine paper, determinism section)

### F-020 · Rust's float formatting breaks exact decimal ties upward, which RFC 8785 forbids

- **Date:** 2026-10-19 · **Phase:** A03 · **Type:** engineering · **Status:** new
- **Statement:** For the double `0x43143ff3c1cb0959` (exactly 1424953923781206.25), Rust's `{}` and `{:e}` formatting print the 17-digit tie as `1424953923781206.3`, while ECMAScript `Number.prototype.toString`, and therefore RFC 8785, require the even digit, `1424953923781206.2`. The `ryu` crate (used by serde_json) and Python's `repr` print `.2`. Spec canonicalization therefore takes its digits from `ryu`, and the RFC 8785 Appendix B number vectors are a unit test.
- **Evidence:** A03-T08 PR (`crates/sonarithm-spec/src/canonical.rs`, test `rfc_8785_appendix_b_numbers`); RFC 8785 Appendix B; ECMA-262 §6.1.6.1.20.
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** ADR-0013, H-08 (spec hashes must match those any RFC 8785 implementation computes, for example in Python or the browser)
- **Papers:** P07 (engine paper, determinism section)

### F-030 · WASAPI shared mode on the development laptop ignores the requested buffer size

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** engineering · **Status:** new
- **Statement:** On the owner's laptop (Realtek audio, Windows 11 build 26300, 48 kHz), the shared-mode engine period is fixed at 480 frames (10 ms): the driver reports the same minimum and maximum period to `IAudioClient3`. cpal 0.18.2 called back every 480 frames for `BufferSize::Fixed(128)`, `Fixed(256)`, `Fixed(512)` and `Default`, with 1,056 frames on the first fill. A requested 128-frame `IAudioClient3` period was clamped to 480.
- **Evidence:** A02-T01 harness, `spikes/cpal-latency` ([#9](https://github.com/DuhItzAniket/SONARITHM/pull/9)), `results/2026-10-19-windows-speakers.json`; cpal 0.18.2 source (`host/wasapi/device.rs`: "The callback period is always GetDevicePeriod()")
- **Evidence level / confidence:** EV-C / Strong for this machine; other drivers may offer smaller periods
- **Affects:** PB-01, PB-02 (the 128-frame soak cannot run at 128 frames on this driver); ADR-0004; R-03
- **Papers:** P07

### F-031 · Key press to cue onset is about 123 ms p95 through cpal in WASAPI shared mode, 2.5 times PB-01

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** benchmark · **Status:** new
- **Statement:** On the development laptop, a trigger on a control thread to the cue's onset in a WASAPI loopback capture of the same endpoint took p50 116.4 ms and p95 123.1 ms (p99 123.8, max 124.6; 200 trials) through cpal 0.18.2 at the 256-frame setting. The 128, 512 and default settings were within 1 ms of that. That misses PB-01 (≤ 50 ms p95) before webview input and IPC are added. The loopback tap excludes time after the audio engine, so the acoustic latency is at least this; acoustic confirmation is pending (the built-in microphone's echo cancellation removed the cue).
- **Evidence:** [#9](https://github.com/DuhItzAniket/SONARITHM/pull/9), `spikes/cpal-latency/results/2026-10-19-windows-speakers.json`; benchmarks-log row "A02 spike (Windows)"
- **Evidence level / confidence:** EV-C / Moderate (one machine; software method)
- **Affects:** PB-01; R-03 (trigger met); ADR-0004; 06 §9
- **Papers:** P07

### F-032 · An OEM enhancement APO adds about 38 ms, 20 dB of gain and a 200 ms tail to everything the app plays

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** engineering · **Status:** resolved in the next batch (2026-12-27) for the desktop app and the CLI's `play`, where the driver allows RAW mode; open for `sonarithm study` (OD-39)
- **Statement:** On the development laptop the default Realtek endpoints process the output stream with an enhancement APO (Nahimic is installed). A −45 dBFS cue reached the loopback tap at −24.4 dBFS (+20.6 dB), with a reverb-like tail of about 200 ms. Opening the same endpoint with `AUDCLNT_STREAMOPTIONS_RAW` returned the cue at −45.0 dBFS and cut the trigger-to-onset time from p50 117 ms to p50 79.2 ms (p95 83.7 ms). cpal 0.18 cannot request RAW mode (cpal #1173). The gain is applied after SONARITHM's limiter, so 06 §10's level guarantees do not hold on such systems.
- **In the desktop app before the change (B05, 2026-12-27, same laptop, default output):** the app opened the device through cpal, in the normal mode. A plain test tone sent at −77.6 dB came out unchanged from 60 to 300 Hz and at 6000 Hz, 0.5 dB louder at 440 Hz, and 12 dB louder at 600, 1500 and 3000 Hz. So how loud a note is also depended on its pitch, which no data asked for.
- **What was changed (2026-12-27):** the app and the CLI's `play` open RAW first, then the normal mode, then cpal (ADR-0016). **Study runs are affected:** `sonarithm study` still opens cpal, so on such a computer how loud a trial is depends on its pitch (OD-39).
- **In the app before and after the change (B05, 2026-12-27):** the app's own notes, a continuous sound within 1 % of each pitch, with the level that the app core sent and the level that Windows measured. The new build reports the output as `raw`. No underrun in either run.

  | Pitch | Sent | Normal mode (611fdaa6) | Louder by | RAW mode (batch-ab614510) | Louder by |
  |---|---|---|---|---|---|
  | 440 Hz | −77.59 dB | −68.85 dB | 8.7 dB | −77.59 dB | 0.0 dB |
  | 600 Hz | −77.59 dB | −65.53 dB | 12.1 dB | −77.59 dB | 0.0 dB |
  | 1500 Hz | −77.58 dB | −66.29 dB | 11.3 dB | −77.58 dB | 0.0 dB |
  | 3000 Hz | −77.59 dB | −68.86 dB | 8.7 dB | −77.59 dB | 0.0 dB |

  At 440 Hz the app's note gained far more than the plain tone. Probably its overtones lie in the range that is made louder; this was not checked.
- **Repeated with nobody at the laptop (B05, 2026-12-27, ff7761f0, RAW mode, no underrun):** the same four pitches again, the same result. Also from 900 to 1800 Hz, and for a live stream, Windows measured the level that was sent; from 110 to 220 Hz it was within 0.02 dB.
- **An output chosen while playing (ff7761f0):** the sound pauses, keeps its place and goes on in RAW mode, at the level that was sent, without an underrun. It was the laptop's only active output, chosen by name and then as the default again, so a change to another output is not tested.
- **The playhead against the sound (ff7761f0, three plays, no underrun):** between 25 ms ahead of and 21 ms behind the point where Windows measures the sound. The gain of about 38 ms that was expected from RAW mode is not confirmed: the one play that could be finished on the build before was 28 ms behind, and the plays differ too much to tell the builds apart. Windows measures before the sound leaves the device, so F-052 stays the better source for the latency.
- **Limits of the measurements:** one laptop and its built-in output, at a volume of −60 dB. The meter is Windows' own, not a microphone, so nothing is known about the loudspeaker. In the comparison of the two builds, one run each, someone used the laptop, and other sessions' builds ran beside most runs.
- **Not tested in RAW mode:** a second output, unplugging the output, a new default output, sleep and wake, Bluetooth, other computers, and a driver that refuses RAW mode, which only unit tests with a stand-in cover.
- **Five minutes without a gap (462ce430, nobody at the laptop):** a sound from 110 to 220 Hz in RAW mode: no underrun, and in 19,022 readings of Windows' meter, at most 32 ms apart, none was silent.
- **Evidence:** [#9](https://github.com/DuhItzAniket/SONARITHM/pull/9) (`raw` mode, `src/direct.rs`); same results file. In the app: B05's driver, scenarios `rawlevel`, with RAW mode off and on, `windowslevel`, `livelevel`, `rawdevice`, `rawclock` and `rawlong`
- **Evidence level / confidence:** EV-C / Moderate (one machine and driver)
- **Affects:** PB-01; 06 §10 (hearing safety), SDR-24 (loudness compensation); R-03; proposed new risk on platform audio processing
- **Papers:** P07

### F-033 · cpal's predicted playback time is about 80 ms earlier than the loopback onset on Windows

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** engineering · **Status:** new
- **Statement:** For the same 200 cues, cpal 0.18.2 reported `playback − callback` as 31.8 ms (p50), while the cue appeared at the loopback tap 112 ms after the callback (p50). Even in RAW mode the tap came 74 ms after the callback. If loopback timestamps are accurate, a playhead extrapolated from cpal's timestamp (06 §9) would run about 80 ms ahead of the sound on this machine. A per-device latency calibration would remove the error.
- **Evidence:** [#9](https://github.com/DuhItzAniket/SONARITHM/pull/9), results file (`reportedMs`, `pathMs`)
- **Evidence level / confidence:** EV-C / Weak (rests on the accuracy of WASAPI loopback timestamps, not cross-checked acoustically)
- **Affects:** 06 §9 (clock synchronization); B04 linked cursor; ADR-0004
- **Papers:** P07

### F-034 · The owned render graph renders the benchmark Score at about 350 times real time without allocating

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** benchmark · **Status:** new
- **Statement:** The owned spike graph renders the 60 s benchmark Score (4 tracks, 10,000 notes, 64 preallocated voices) offline on one core:
  - 349×, 361× and 352× real time at 128-, 256- and 512-frame blocks (median of 3);
  - CPU per 256-frame block: p50 14.4 µs, p99 24.0 µs.

  Through cpal for 120 s at the 480-frame WASAPI period:
  - p99 is 85.7 µs per callback (0.86% load), with no deadline misses;
  - pinned to 4 E-cores, p99 is 151.5 µs.

  `process` runs inside `assert_no_alloc` in debug builds without aborting. The output is bit-identical at block sizes 64, 256 and 1000.
- **Evidence:** [#98](https://github.com/DuhItzAniket/SONARITHM/pull/98), `spikes/render-graph/README.md`; benchmarks-log row "A02 spike (Windows)"
- **Evidence level / confidence:** EV-C / Strong (one machine)
- **Affects:** PB-02, PB-03 (A05); ADR-0004
- **Papers:** P07

### F-035 · Firewheel 0.14 matches the owned graph bit for bit at equal CPU, but adds 43 crates and allocates on the audio thread by default

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** engineering · **Status:** new
- **Statement:** With the same voice, gain and limiter code, Firewheel 0.14.0 produced the same samples as the owned graph (null residual −∞ over 5.76M samples). It ran at 337× real time offline against 361×, with a real-time p99 of 85.4 µs against 85.7 µs. It added 43 crates and about 28,100 lines with 81 `unsafe` occurrences, but no synthesis voices (a stated non-goal). Its default `BufferOutOfSpaceMode::AllocateOnAudioThread` allocates on the audio thread when an event buffer fills; `Panic` avoids it.
- **Evidence:** [#103](https://github.com/DuhItzAniket/SONARITHM/pull/103), `spikes/render-graph/src/fw.rs` and README comparison table; unit test `firewheel_matches_owned_graph`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** ADR-0004 (the graph choice); R-04
- **Papers:** P07

### F-036 · A render-graph contract that hosts an engine context must split into a control half and a real-time processor

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** engineering · **Status:** new
- **Statement:** Firewheel's `FirewheelContext` is `!Send`, and its `update` is not real-time safe; only `FirewheelProcessor::process` may run on the audio thread. The draft contract therefore has a non-real-time control half (`prepare`, `update`, `seek`; no `Send` bound) and a `GraphProcessor` that moves to the audio thread, matching 06 §2. The owned graph fits the same shape: its whole schedule goes to the processor at prepare time, and a seek is one atomic store.
- **Evidence:** [#98](https://github.com/DuhItzAniket/SONARITHM/pull/98), [#103](https://github.com/DuhItzAniket/SONARITHM/pull/103), `spikes/render-graph/src/graph.rs`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 06 §3, §6 (the `RenderGraph` and `AudioBackend` sketches); A05-T02
- **Papers:** none yet

### F-037 · Miri on Windows reports undefined behaviour in std's allocator whenever a global allocator wraps `System`

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** engineering · **Status:** new
- **Statement:** Under Miri (nightly 1.101.0, 2026-10-17, target `x86_64-pc-windows-msvc`), the spike's Firewheel test stopped with a Stacked Borrows error, and with a Tree Borrows error. Both were raised inside std's `sys::alloc::windows` while an over-aligned buffer was freed through `assert_no_alloc`'s global allocator. A 15-line program with a pass-through `#[global_allocator]` over `System` and one 128-byte-aligned `Box` reproduces both; on the `x86_64-unknown-linux-gnu` target it runs clean. With Miri's built-in allocator the Firewheel test passes. The report is therefore not attributable to Firewheel or to the spike's code.
- **Evidence:** [#103](https://github.com/DuhItzAniket/SONARITHM/pull/103) README, Miri section; reproduction program in the [A02 worklog entry](../sdlc/worklog/2026-10-19-a02-spikes.md)
- **Evidence level / confidence:** EV-C / Moderate. TODO(verify): whether a rust-lang/rust or rust-lang/miri issue already tracks it
- **Affects:** testing-strategy (Miri runs: use the Linux target or Miri's allocator); R-04
- **Papers:** none yet

### F-038 · assert_no_alloc is BSD-1-Clause, which deny.toml does not allow

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** engineering · **Status:** triaged (2026-10-19: the coordinator, under the owner's delegation, approved `allocation-counter` 0.8.1 in place of `assert_no_alloc` for A05-T10, F-054. No licence or allow-list change; allowing BSD-1-Clause later stays the owner's choice)
- **Statement:** `assert_no_alloc` 1.1.2, which the coding standards name for the real-time allocation check, is licensed BSD-1-Clause. `cargo deny check licenses` with the repository's `deny.toml` rejects it. Every other spike dependency, including Firewheel's 43 crates, passes.
- **Evidence:** [#98](https://github.com/DuhItzAniket/SONARITHM/pull/98) (DoD notes); `cargo deny check licenses` run on `spikes/render-graph` with the root `deny.toml`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** deny.toml (an allow-list change with rationale, or another crate) before A05; ADR-0010
- **Papers:** none yet

### F-039 · Offline renders are bit-identical across Linux, Windows and macOS on x86-64 and AArch64 when the render path avoids the platform maths library

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** benchmark · **Status:** new
- **Statement:** These renders produced the same SHA-256 on four machines (Linux x86-64, Windows x86-64 and macOS AArch64 CI runners, and the owner's laptop): the 60 s benchmark Score through the owned graph and through Firewheel, with polynomial sines, plan-time `libm` and basic IEEE 754 arithmetic. The Score bytes were also identical. A variant calling `f32::sin` per sample differed by OS at −144.5 dBFS (Windows) and −150.5 dBFS (macOS) against Linux, with ΔLUFS 0.0000, inside PB-06 (≤ −90 dBFS, ≤ 0.1).
- **Evidence:** [#104](https://github.com/DuhItzAniket/SONARITHM/pull/104) and its `spike-a02-determinism` workflow run; `spikes/render-graph/README.md`
- **Evidence level / confidence:** EV-C / Strong (single-threaded, fixed blocks, no SIMD intrinsics)
- **Affects:** PB-06; ADR-0013; 06 §8; H-08
- **Papers:** P07

### F-040 · A 1 MB binary Tauri response takes about 12 ms p95 on the development laptop and 8 ms or less on CI runners

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** benchmark · **Status:** new
- **Statement:** A Tauri 2.12.4 command returning `ipc::Response` with 1 MB had these round-trip times, all inside PB-09 (≤ 30 ms):
  - development laptop, WebView2 155 (3 runs of 100): p50 10.0–10.4 ms, p95 11.5–11.8 ms;
  - the same, pinned to 4 E-cores: p95 15.7–20.7 ms;
  - CI runners (one run each): p95 7.8 ms on Windows (WebView2 154), 8 ms on macOS (WKWebView, AArch64) and 7 ms on Linux (WebKitGTK 2.52.6 under Xvfb).

  10 MB took p50 80.5–81.6 ms on the laptop.
- **Evidence:** [#101](https://github.com/DuhItzAniket/SONARITHM/pull/101), `spikes/tauri-webview/results/ipc-windows-*.json` and the `spike-a02-tauri` workflow artifacts; benchmarks-log rows "A02 spike (WebView2/WKWebView/WebKitGTK)"
- **Evidence level / confidence:** EV-C / Moderate (CI runners are virtual machines; WKWebView and WebKitGTK timers have 1 ms resolution)
- **Affects:** PB-09; ADR-0002; 09 §2
- **Papers:** P07

### F-041 · JSON costs 3.4 times as much as binary in Tauri IPC, and 30 Hz Channel messages arrive in about 2 ms

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** benchmark · **Status:** new
- **Statement:** On the development laptop (WebView2 155):
  - returning 1 MB as a JSON array took p50 34–35 ms against 10.0–10.4 ms as binary;
  - 1 KB binary Channel messages at 30 Hz arrived one-way in p50 1.8–1.9 ms and p95 2.1–2.4 ms;
  - a burst of 64 KB Channel messages moved 147–156 MB/s.

  On the macOS CI runner the 30 Hz stream arrived at only 8 messages per second (max one-way 107 ms). That is consistent with App Nap or timer coalescing of a background app, a hypothesis to check on a real Mac.
- **Evidence:** [#101](https://github.com/DuhItzAniket/SONARITHM/pull/101) results and workflow artifacts
- **Evidence level / confidence:** EV-C / Moderate (Windows); EV-D / Weak (the macOS observation)
- **Affects:** 09 §2 (no JSON on hot paths; meters on Channels); 06 §2 telemetry pump on macOS
- **Papers:** none yet

### F-042 · A strict CSP without the IPC origins silently turns Tauri's binary IPC into JSON

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** engineering · **Status:** new
- **Statement:** With `default-src 'self'` and no `connect-src ipc: http://ipc.localhost`, Tauri 2.12.4 on WebView2 fell back to its postMessage IPC without an error. A command returning `ipc::Response` then delivered a JSON number array instead of an `ArrayBuffer`. Adding the two origins to `connect-src` restored the binary path.
- **Evidence:** [#101](https://github.com/DuhItzAniket/SONARITHM/pull/101) (README; `tauri.conf.json`)
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 09 §4 (CSP); B01 (a test that the binary path is in use)
- **Papers:** none yet

### F-043 · In WebView2, a moving playhead over a 1M-point waveform holds 60 fps on both GPUs, but a full 1M-point redraw every frame does not on the integrated GPU

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** benchmark · **Status:** new
- **Statement:** On a 2016 × 630 WebGL2 canvas in WebView2 155 on a 60 Hz panel, these cases ran at 60 fps on both the Intel UHD and the RTX 4050, with at most 0.6 ms of script per frame:
  - a CSS-transformed playhead over a 1M-point waveform drawn once;
  - the waveform reduced by M4 per pixel column (Intel GPU time p50 1.7 ms);
  - a 2048 × 512 scrolling spectrogram (Intel GPU time p50 1.7 ms).

  Redrawing all 1M points every frame reached 37 fps on the Intel GPU (GPU p50 26 ms) and 60 fps on the RTX 4050 (GPU p50 0.6 ms).
- **Evidence:** [#102](https://github.com/DuhItzAniket/SONARITHM/pull/102), `spikes/tauri-webview/results/webgl-windows-*.json`
- **Evidence level / confidence:** EV-C / Strong (one machine)
- **Affects:** PB-08; ADR-0002; notes/05 §6; 09 §2 (`view_get` M4 tiles)
- **Papers:** P07

### F-044 · The WebView2 switch `--force_high_performance_gpu` moves WebGL to the discrete GPU of a hybrid laptop

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** engineering · **Status:** new
- **Statement:** On the development laptop (Intel UHD plus RTX 4050), WebView2's default WebGL renderer was the Intel GPU. Passing `--force_high_performance_gpu` through Tauri's `additional_browser_args` gave "ANGLE (NVIDIA, NVIDIA GeForce RTX 4050 Laptop GPU …)", and `--force_low_power_gpu` kept the Intel GPU. Tauri's default browser arguments must be repeated when replacing them.
- **Evidence:** [#102](https://github.com/DuhItzAniket/SONARITHM/pull/102) (renderer strings in the results)
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** B04-T02: the `gpu` setting (`highPerformance` adds this switch to wry's default WebView2 arguments; the host retries without it if WebView2 refuses, 09 §7, 12 §3); 09 §1
- **Papers:** none yet

### F-045 · In WebView2, React Aria's Tree is a tree grid whose row names repeat the expand button label

- **Date:** 2026-10-19 · **Phase:** A02 · **Type:** accessibility · **Status:** new
- **Statement:** A UI Automation dump of the A02 prototype in WebView2 155 found the expected roles: the Tree, Toolbar, toggle button, Slider, radio group, landmarks and the `role="application"` explorer. It also found three things for the walkthroughs to check:
  - React Aria Components 1.22's Tree is exposed as a tree grid, and each row's cell is named from its whole content, including the expand button: "Collapse temps.csv, 20 rows temps.csv, 20 rows";
  - `SliderOutput` is a `status` live region;
  - React Aria adds live regions of its own next to the app's announcer.

  `UiaRaiseNotificationEvent` on the window's host provider returned success. No screen reader was run.
- **Evidence:** [#107](https://github.com/DuhItzAniket/SONARITHM/pull/107), `spikes/tauri-webview/results/a11y-uia-windows.txt`
- **Evidence level / confidence:** EV-D / Weak (an automated tree dump, not a screen-reader session)
- **Affects:** ADR-0003; OD-05; A11Y-17; 08 §4–5; B02 tree component
- **Papers:** none yet

### F-046 · NVDA 2026.3 speaks the managed live regions as designed but nothing from the host's UI Automation notifications

- **Date:** 2026-10-29 · **Phase:** A02 · **Type:** accessibility · **Status:** new
- **Statement:** An agent ran the A02 NVDA walkthrough (steps 1–19) on HW-01 with NVDA 2026.3 and WebView2 156. It read the Speech Viewer, and nobody listened. What it found:
  - **Live-region route.** Each announcement was spoken once. Ten updates sent within 1 ms gave only "Rapid update 10 of 10", and ten chart steps over 314 ms gave only the last point (supersede, A11Y-17). The assertive alert was spoken.
  - **Native route.** `UiaRaiseNotificationEvent` on the top-level window's host provider returned success for every call, but NVDA spoke none of them. With both routes on, the text was spoken once.
  - **Tree.** React Aria's Tree is announced as a "table", with "not selected" on every row. The doubled row name of F-045 appears in browse mode only.
  - **Chart explorer.** The `role="application"` explorer gives focus mode and stale-point dropping, but NVDA does not speak the role.

  One likely cause for the silent native route: NVDA drops notifications whose sender is not a native UIA element. TODO(verify), for example with NVDA's debug log or a different sender element.
- **Evidence:** `spikes/tauri-webview/results/a11y-windows-nvda.json`; [gate report, Spike 5](../sdlc/reviews/A02-prototype-gate.md#nvda-agent-driven-speech-viewer-transcript)
- **Evidence level / confidence:** EV-C / Moderate (one screen reader, one machine; a Speech Viewer transcript with no timing, no listener)
- **Affects:** OD-05; ADR-0003; A11Y-17; 08 §4–5; B02 tree component; B03 announcer
- **Papers:** none yet

### F-070 · CSV ingest of 1M rows × 5 columns takes about 0.51 s on the development laptop and 0.91 s on four E-cores, inside PB-05

- **Date:** 2026-10-19 · **Phase:** A04 · **Type:** benchmark · **Status:** new
- **Statement:** `sonarithm_data::read_bytes` on a 46 MB synthetic CSV (1M rows: an ISO-8601 timestamp with offset, a float, an integer, a 4-level category, a ratio), including encoding and dialect sniffing, column type inference, semantic inference and provenance normalization, took a median of 506 ms (95% CI 504–509 ms, 10 samples) on HW-01 and 912 ms (904–921 ms) on HW-01e. Without semantic inference it took 433 ms and 792 ms. PB-05 allows 1.5 s; the HW-01 result is 34% of the budget, below the 50% at which 12 §8 asks for a re-measurement, and the four-E-core stand-in is 61%.
- **Evidence:** criterion bench `pb05_csv_ingest_1m_rows_5_columns` in `crates/sonarithm-data/benches/csv_ingest.rs` (release profile, Rust 1.99.0, criterion 0.8.2, single-threaded ingest); A04 PRs; benchmarks-log row "A04"
- **Evidence level / confidence:** EV-C / Moderate (one machine, other processes running; HW-01e is a stand-in for the reference laptop, not the reference laptop)
- **Affects:** PB-05; NFR-01; 03; 10 §2
- **Papers:** P07

### F-071 · arrow-ipc 60 and calamine 0.37 panic or allocate what a malformed file declares, so the data layer validates and contains them

- **Date:** 2026-10-19 · **Phase:** A04 · **Type:** engineering · **Status:** new
- **Statement:** Short local fuzzing runs (90–300 s per target, cargo-fuzz with ASan on Windows) found four ways untrusted files stopped the process in third-party readers: arrow-ipc allocated a buffer of a block's declared body length and an LZ4 buffer's declared uncompressed size (2^58 bytes), and panicked on a validity bitmap shorter than its column (in arrow-buffer); calamine panicked in `Range::range` on a zero-width range and allocates a sheet's whole bounding box (two cells at A1 and XFD1048576 ask for about 17 billion cells). `sonarithm-data` now checks IPC framing, buffer bounds and declared uncompressed sizes against the input and the limits before decoding, streams XLSX cells and checks the bounding box against the cell limit before allocating it, and turns decoder panics into `SNR-DATA-001` errors. After the fixes, one-hour runs found nothing (`csv_read` 692,702 inputs, `xlsx_read` 5.0 million) and neither did a ten-minute `json_read` run (1.7 million). The first Linux run of `columnar_read` (the two-minute smoke run on the A04-T10 pull request) found one more, after decoding: arrow-array's `normalized_keys` asserts that a dictionary has values, and a fuzzed file's provenance column was a dictionary with none. That panic was outside the decoder containment, so `sonarithm-data` now converts dictionary keys itself and reports keys outside the values instead of clamping them. The next run found a 1.8 KB Parquet file on which parquet 60's page-header decoder spent about 12 s before failing (a libFuzzer timeout, not a crash): parquet skips Thrift fields it does not know without bounding their declared sizes, and on its page-header reader a skip past the end of input succeeds silently, so an unknown field holding a list of 268 million UUIDs looped for seconds (by the same code, read but not fuzzed, booleans in a collection are skipped as zero bytes, which allows the same in the footer). `sonarithm-data` now walks the footer and every page header with its own bounded Thrift reader before parquet decodes them, which rejects that file at once ([#146](https://github.com/DuhItzAniket/SONARITHM/issues/146)). The run after that found a file whose timestamp field had an empty time-zone string: the Arrow format treats it as no time zone and arrow-ipc writes it back as none, so the loaded table failed its own round trip; Arrow IPC and Parquet loads now remove empty time zones at any depth. The first nightly run (2026-10-20) found a file without record batches whose provenance column was a dictionary of a union without members: arrow-data panics building even an empty column of that type, again after decoding and outside the containment, so loads now check that Arrow can build an empty column of every field type. Allocation failures cannot be caught, and other formats (Parquet, ODS, XLS, XLSB) have not shown these failures yet but are not proven safe.
- **Evidence:** fuzz targets `csv_read`, `json_read`, `xlsx_read`, `columnar_read` in `crates/sonarithm-data/fuzz`; regression inputs in `crates/sonarithm-data/tests/corpus/fuzz` and the tests `fuzzer_findings_stay_fixed`, `a_dictionary_without_values_has_only_null_indices`, `a_list_of_uuids_larger_than_the_input_is_rejected`, `parquet_written_by_pyarrow_passes_the_thrift_walk`, `empty_time_zones_are_removed_at_any_depth`, `types_without_an_empty_column_are_rejected`, `declared_lengths_past_the_end_are_rejected_before_allocation`, `compressed_buffers_must_declare_sizes_within_the_limits` and `far_apart_cells_hit_the_cell_limit_instead_of_allocating_their_bounding_box`
- **Evidence level / confidence:** EV-C / Moderate (minutes of fuzzing, not hours; on Windows, libFuzzer treats even a caught panic as a crash, so panic containment is checked by unit tests and by the Linux nightly run)
- **Affects:** NFR-05; 10 §2 ("run untrusted input through fuzzed parsers"); 12 §6
- **Papers:** none yet

### F-090 · Debug info and incremental caches made up most of 70 GB of build output across four agent worktrees

- **Date:** 2026-10-19 · **Phase:** A05 · **Type:** engineering · **Status:** new
- **Statement:**
  - Four parallel agent worktrees held about 70 GB of `target/` output after a day of stacked rebases. The largest was 37.3 GB: 20.7 GB in `debug/deps` and 13.0 GB in `debug/incremental`. Incremental caches alone were about 25 GB across the three largest worktrees.
  - On a clean build of the workspace test binaries at commit 43bc462 (Windows, `CARGO_INCREMENTAL=0`), line-table debug info for workspace crates and none for dependencies cut the build from 982 MB to 528 MB. PDB files went from 370 MB to 135 MB and rlibs from 444 MB to 228 MB. Wall time was 33 s against 25 s, from one run each.
- **Evidence:** this PR; scratch measurement with `cargo test --workspace --no-run` into two target directories, the second with `--config 'profile.dev.debug="line-tables-only"' --config 'profile.dev.package."*".debug=false'`; robocopy size listing of the worktrees before cleanup
- **Evidence level / confidence:** EV-D / Moderate (one machine, one run per configuration)
- **Affects:** dev-environment.md "Disk usage"; root `Cargo.toml` profiles
- **Papers:** none yet

### F-080 · A polarity flip mirrors pitches in the pitch space's own coordinate, which equals the cents mirror only in log-frequency

- **Date:** 2026-10-19 · **Phase:** A06 · **Type:** engineering · **Status:** new
- **Statement:** NUMISONA applies negative polarity to the scale position (`u → 1 − u`) before the pitch space, so equal data steps stay equal steps in the chosen space for both polarities. A flip therefore mirrors pitches in that space's coordinate. In the default log-frequency space (SDR-09) this is exactly the cents mirror `low + high − pitch` of 05 §4.2 invariant 4; in linear-frequency, mel, ERB-rate and Bark it is not. For 400–1400 Hz in linear frequency, a pitch at a quarter of the range (650 Hz) flips to 1150 Hz, while the cents mirror would give about 860 Hz.
- **Evidence:** A06-T03 PR (`crates/engines/sonarithm-numisona/src/polarity.rs`), property test `sdr_15_polarity_flip_symmetry` (mirror in every space's coordinate; cents mirror within 1e-9 cents in log-frequency)
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 05 §4.2 invariant 4 (clarified to "mirrors within the range in the pitch space"), SDR-09, SDR-15
- **Papers:** none yet

### F-081 · Spec v0.1 can express 8 of Erie's 15 documented encoding channels, and neither sequential composition nor intervals

- **Date:** 2026-10-19 · **Phase:** A06 · **Type:** engineering · **Status:** new
- **Statement:** Of the 15 encoding channels in Erie's documentation, NUMISONA's importer maps 8 onto spec v0.1: `time`, `pitch`, `duration`, `tapCount`, `loudness` and `pan` closely, and `tapSpeed` (as tap counts) and `detune` (as pitch in cents) approximately. The other 7 (`time2`, `repeat`, `speechBefore`, `speechAfter`, `postReverb`, `modulation`, `harmonicity`) have no v0.1 equivalent, nor do 3D pan, `roundToNote` in Analysis mode (SDR-10) or the `fold`, `density`, `quantile`, `boxplot` and `diffing` transforms. A `sequence` becomes one spec per stream, because a v0.1 spec overlays its tracks and has no sequential composition. On the 8-spec gallery subset, every imported spec validates and the report lists 19 approximated or unmapped constructs.
- **Evidence:** A06-T08 PR (`crates/engines/sonarithm-numisona/src/import/erie.rs`; `tests/erie_gallery.rs` and its snapshots); [Erie documentation](https://see-mike-out.github.io/erie-documentation), encoding and stream pages, read 2026-10-19
- **Evidence level / confidence:** EV-C / Moderate (the documentation does not state every default, such as Erie's default pitch range and band, so some mappings rely on SONARITHM's defaults)
- **Affects:** SDR-05; 04 §9; candidate spec minor versions (sequential composition, intervals, per-event speech); the broader importer in C05
- **Papers:** none yet

### F-082 · The encoder needs default ranges that no design rule fixes; three are recorded as proposals

- **Date:** 2026-10-19 · **Phase:** A06 · **Type:** engineering · **Status:** new
- **Statement:** RFC-0001 gives constant defaults for duration (0.25 s), taps (1) and loudness (−18 dB), but no range for a field mapped to them, and A11Y-13's redundant encodings need one. NUMISONA uses three proposals, each reported as `Info` when applied: duration 0.1–0.3 s (the ~100 ms event floor behind SDR-20, INFER, up to the 1/3 s inter-onset interval of the default pace, SDR-19); taps 1–8 (the channel's RFC bounds); loudness −24 to −12 dB (±6 dB around the default; SDR-23 warns against mapping loudness at all). At the default pace and duration, 8 taps last 31 ms each, below the ~100 ms floor, so the encoder warns that taps may fuse; redundant taps need a slower pace or longer notes to be countable.
- **Evidence:** A06-T04 PR (`crates/engines/sonarithm-numisona/src/encode.rs` constants `PROPOSED_DURATION_RANGE_S`, `TAPS_RANGE`, `PROPOSED_LOUDNESS_RANGE_DB`; test `sdr_20_taps_that_may_fuse_warn`); render plan splits a note into equal taps (`sonarithm-render` plan builder)
- **Evidence level / confidence:** EV-C / Weak (the values are design proposals; no listening study supports them yet)
- **Affects:** A11Y-13, SDR-19, SDR-20, SDR-23; sound-design §1 (proposals need a finding before they are settled); H-01 (redundant encodings for BLV point estimation); a candidate experiment on countable tap rates
- **Papers:** none yet

### F-083 · NUMISONA compiles 100k rows × 4 tracks in 35 ms on the development laptop and 54 ms on four E-cores, inside PB-04

- **Date:** 2026-10-19 · **Phase:** A06 · **Type:** benchmark · **Status:** new
- **Statement:** Compiling a spec with four tone tracks over 100,000 preloaded rows, through the real compiler with NUMISONA (validation, defaults, encoding, Score invariant check), takes 35.1 ms median on HW-01 and 54.3 ms on HW-01e (four E-cores), 18% and 27% of PB-04's 200 ms. A million rows take 135 ms with one track and 362 ms with four on HW-01, and 192 ms and 545 ms on HW-01e, inside the 1 s budget. Two hot-path changes before the final measurement cut the HW-01 times by about 40% (from 59, 209 and 594 ms): reading the provenance columns only when a confidence column exists, and resolving a constant timbre once per track instead of once per note.
- **Evidence:** A06-T09 PR, criterion group `pb04_compile` (`crates/engines/sonarithm-numisona/benches/compile.rs`), 20 samples per benchmark, release profile, Rust 1.99.0, criterion 0.8.2; HW-01e via `ProcessorAffinity = 0xF0000`; [benchmarks log](benchmarks-log.md) "A06"
- **Evidence level / confidence:** EV-C / Moderate (one machine; HW-01e is a stand-in for the reference laptop, 12 §8)
- **Affects:** PB-04, NFR-01; the A06 exit criterion "Compile ≤ 200 ms for 100k rows × 4 tracks"
- **Papers:** P07 (engine paper, compile performance)

### F-084 · NUMISONA calls a series volatile beyond three trend reversals, the most the cited density study used

- **Date:** 2026-10-19 · **Phase:** A06 · **Type:** engineering · **Status:** resolved in part (2026-12-06)
- **Statement:** SDR-21 asks that volatile series be slowed or smoothed, because trend reversals hurt estimates more than density (Nees & Walker 2008). The encoder counts sign changes between successive non-zero steps of the pitch field and, above three reversals, reports `SNR-ENG-012` with the count and rate and advises a `smooth` transform or a slower pace; it never alters the data. Three is the largest reversal count the research notes report for the study's stimuli ("one or three reversals"), so the exact levels need checking against the paper (TODO(verify)). Without hysteresis, noisy series exceed it easily: the DS-001-like temperature example reverses 76 times in 120 points.
- **Evidence:** A06-T09 PR (`encode::STUDIED_REVERSALS`, test `sdr_21_volatile_series_get_smoothing_advice`); research notes 02 §2 (Nees & Walker 2008)
- **Evidence level / confidence:** EV-C / Weak (the threshold is anchored on a summary of the study, not the paper itself)
- **Affects:** SDR-21; ECHOMETRIC lint (C05), which should own this check with hysteresis; H-02 and EXP-002 (reversals × density)
- **Papers:** none yet
- **Update (2026-12-06, C05-T07):**
  - The check moved to ECHOMETRIC's lint pass, as `SNR-LINT-002`.
  - The threshold of 3 stands (F-110 resolved its TODO(verify)), and the default count is unchanged.
  - Hysteresis, which this finding suggested, is available as an INFER option behind `lint.experimental`, because no evidence sets the band's size. The DS-001-like series' 76 reversals are still reported by default.

### F-110 · Nees & Walker (2008) crossed 1, 2, 4 and 8 points/s with 0, 1, 2 and 3 reversals, but publish no generating function

- **Date:** 2026-10-19 · **Phase:** A08 · **Type:** literature · **Status:** new
- **Statement:** The study's graphs crossed four densities (1, 2, 4, 8 points/s) with four trend-reversal levels (0, 1, 2, 3), each initially rising or falling (counterbalanced). Every graph was a stock price over a 10-hour day at 1 s per hour, spanning $6–$106 and reaching both ends, sounded as 125 ms piano tones with 10 ms ramps (10.125 s per graph), without reference tones or clicks; every hour from 8 a.m. to 6 p.m. was queried in random order (Exp. 1, N = 32), and Exp. 2 asked for the local trend of each hourly interval (increased, decreased, stayed the same; N = 32). The paper gives no generating function (Fig. 1 is labelled schematic) and no point count; 10·d + 1 points (11, 21, 41, 81) is inferred from the duration and the figure. The published top frequency, 1979.5 Hz for MIDI B6, differs from equal temperament (1975.5 Hz), probably a typo. This resolves the TODO(verify) in F-084: three is the largest studied reversal count, so NUMISONA's volatility threshold of three stands.
- **Evidence:** Nees & Walker (2008), ACM TAP 5(3), Art. 13, [doi:10.1145/1402236.1402237](https://doi.org/10.1145/1402236.1402237), §2.1.3–2.1.6 and §3.1, read from the author PDF; GEN-001 module documentation (`sonarithm_echometric::harness::generators::reversals`); tests `sdr_19_gen_001_reproduces_the_studied_densities`, `sdr_21_gen_001_reproduces_the_studied_reversal_levels`
- **Evidence level / confidence:** EV-L / Strong (read from the full text); the point counts and schematic shapes are inferences (EV-D)
- **Affects:** SDR-19, SDR-20, SDR-21; F-084; GEN-001; H-02, H-03; the research notes 02 §2 summary ("one or three reversals" describes a result, not the levels)
- **Papers:** P01, P03

### F-111 · Smith & Walker (2005) used a single price series whose values are not published; its stated 200–1900 Hz is rounded

- **Date:** 2026-10-19 · **Phase:** A08 · **Type:** literature · **Status:** new
- **Statement:** Both studies sounded one series, a stock over a 10-hour day with two values per hour: $50 open, $84 maximum, $10 minimum, close equal to the open. The paper does not tabulate the values; Fig. 2 plots the hourly answers (within about ±$2). Study 1 played 20 sine tones of 0.5 s (10 s) while Study 2 glided through 21 values, so whether the 6 p.m. close sounded is ambiguous. The mapping $ = 0.0765·f^0.9256 gives 193.4 Hz for $10 and 1927.6 Hz for $84, which the paper rounds to "200–1900 Hz". The reference tone's beep rate, length and level are not published. Every hour was queried in random order (11 per test). GEN-002 therefore rebuilds the series from the stated anchors and Fig. 2, puts the $84 maximum at 10:30 and records this as a deviation.
- **Evidence:** Smith & Walker (2005), Applied Cognitive Psychology 19(8):1065–1087, [doi:10.1002/acp.1146](https://doi.org/10.1002/acp.1146), pp. 1069–1070, 1074, 1076, read from the author PDF; GEN-002 (`sonarithm_echometric::harness::generators::prices`, `FIG2_HOURLY`); test `sdr_17_gen_002_dynamic_reference_is_the_maximum_while_rising_and_the_minimum_while_falling`
- **Evidence level / confidence:** EV-L / Strong for the stated parameters; the reconstructed half-hour values are EV-D (figure-read)
- **Affects:** SDR-16, SDR-17, SDR-22; GEN-002; DS-002; the gallery item for context cues (A08-T02); H-01
- **Papers:** P01, P03

### F-112 · Tucker Brown et al. (2022) define SNR as t_d·√N_t/σ over box transits; positions are not published

- **Date:** 2026-10-19 · **Phase:** A08 · **Type:** literature · **Status:** new
- **Statement:** The light curves had 1000 points with box-shaped transits 10% of the length wide and a "fractional transit depth" of 25, Gaussian noise, and 0, 1 or 2 transits; SNR = t_d·√N_t/σ, with N_t the points in a transit, at levels 3, 5, 7, 10, 30 and 100 (18 curves, 6 without a signal). With astronify's percent depth on its default baseline of 100, N_t = 100 and σ = 250/SNR (inferred; Fig. 1 agrees). Transit positions, the noise of the zero-signal curves, seeds and the astronify version are not stated. The sonification mapped each curve's range linearly onto 440–880 Hz, one tone per point every 0.01 s with 0.2 s notes; astronify's current defaults (0.5 s notes, 100–10 000 Hz) differ.
- **Evidence:** Tucker Brown, Harrison, Zanella & Trayford (2022), MNRAS 516(4):5674–5683, [doi:10.1093/mnras/stac2590](https://doi.org/10.1093/mnras/stac2590), §2.1–2.2, read from the accepted version arXiv:2209.04465v1 (the published PDF was not reachable); GEN-003 (`sonarithm_echometric::harness::generators::transits`); test `sdr_40_gen_003_noise_follows_the_published_snr_definition`
- **Evidence level / confidence:** EV-L / Strong for the definition and levels; Moderate for the inferred units
- **Affects:** SDR-40; GEN-003; F-010; P03 benchmark task
- **Papers:** P01, P03

### F-113 · Elmquist et al. (2024) give the added noise as both "0.02 − 20" and "20% to 0.2%"; σ = 0.07 over 300 items gives the published r ≈ 0.95

- **Date:** 2026-10-19 · **Phase:** A08 · **Type:** literature · **Status:** new
- **Statement:** The Parallel Chords discrimination task asks which of axes B, C, D correlates most strongly with A; 300 items per axis, A and the target ~ N(i/300, 0.07²), the two distractors ~ N(i/300, (0.07 + Δσ)²), values outside [0, 1] redrawn, data normalized last, positive and negative correlations. The equation legend gives Δσ as "(0.02 − 20)" while the prose gives 20 levels from 20% to 0.2% (the thresholds in Table 2 read as percent), so GEN-004 takes Δσ in range units, 0.002–0.2. The level spacing and the normalization method are not stated. GEN-004 reproduces the published target strength: r = 0.94 for the target at seed 20261019 (pinned manifest), against r ≈ 0.95 in the paper.
- **Evidence:** Elmquist et al. (2024), Personal and Ubiquitous Computing 28(5):657–676, [doi:10.1007/s00779-024-01795-8](https://doi.org/10.1007/s00779-024-01795-8), §5.1–5.2, Eqs. 1–4, Table 2, read from the open-access PDF; GEN-004 (`sonarithm_echometric::harness::generators::correlation`); tests `sdr_40_gen_004_the_target_is_the_strongest_correlation`, `gen_004_manifest_is_pinned`
- **Evidence level / confidence:** EV-L / Strong for the equations; the unit of Δσ is an interpretation (Moderate)
- **Affects:** SDR-40; GEN-004; P03 benchmark task
- **Papers:** P01, P03

### F-050 · The master limiter keeps stress Scores at −1.16 dBTP or below, measured by an independent BS.1770 meter

- **Date:** 2026-10-19 · **Phase:** A05 · **Type:** engineering · **Status:** new
- **Statement:** The A05 true-peak limiter estimates inter-sample peaks with a 4× polyphase interpolator (48-tap Blackman-windowed sinc), aims 0.2 dB under the −1 dBTP ceiling, and adds 2 ms of look-ahead (101 frames of latency at 48 kHz). Two stress Scores, rendered offline at 48 kHz, were measured with `ebur128` 0.1.10 in true-peak mode:
  - 16 simultaneous band-limited square waves (A5 up to A6 + 1100 cents) at +12 dB track gain: −1.186 dBTP;
  - saw sweeps over six octaves, 8-tap notes and earcons at +12 to +18 dB: −1.162 dBTP.

  Both stay below −1 dBTP, and in both the limiter was engaged (sample peaks above 0.8). Signals below the ceiling pass bit for bit after the delay.
- **Evidence:** A05-T09 PR, `crates/sonarithm-render/tests/hearing_safety.rs` (`the_true_peak_never_exceeds_minus_1_dbtp`, printed values)
- **Evidence level / confidence:** EV-C / Moderate (two synthetic stress cases, one meter)
- **Affects:** NFR-10; 06 §10; sound-design §12 HS-02; the export loudness targets (sound-design §6.3)
- **Papers:** P07

### F-051 · In WASAPI exclusive mode, HW-01's Realtek driver signals two or three events per hardware period and queues about 100 ms

- **Date:** 2026-10-19 · **Phase:** A05 · **Type:** engineering · **Status:** new
- **Statement:** On HW-01 (Realtek(R) Audio speakers, 48 kHz), the A05 `WasapiBackend` in event-driven exclusive mode got a 144-frame buffer (3 ms minimum period), but events arrived in clusters: one gap of about 6.5 ms, then two or three events within 0.3 ms. Every event accepted a full 144-frame buffer. By the device clock (`IAudioClock`), frames written ran about 5000 frames (about 104 ms) ahead of frames played, with 0 underruns, in a 1 s silent run. When the backend skipped the extra events to keep two buffers queued, the device clock stopped and the stream stalled. So on this driver, exclusive mode may not reduce output latency at all. Only the cable test can show the real figure (ADR-0016 confirmation).
- **Evidence:** A05-T13 PR, silent test `wasapi_opens_the_default_device_exclusively_and_silently` (`buffer_frames: 144`, reported latency 104.2 ms, 0 xruns) and a temporary trace of event times and clock positions
- **Evidence level / confidence:** EV-C / Moderate (one device, one driver, a 1 s run)
- **Affects:** ADR-0016 (exclusive mode as the low-latency option); PB-01; R-03
- **Papers:** P07

### F-052 · Through the engine's command path, RAW shared mode measures 104 ms p95 key-to-onset in the loopback self-test, and the engine's prediction is 83 ms early

- **Date:** 2026-10-19 · **Phase:** A05 · **Type:** benchmark · **Status:** new
- **Statement:** The A05 latency tool sends 200 cues through `Command::Cue`, spaced 300–600 ms apart (seeded), and captures the output's WASAPI loopback. On HW-01 with `WasapiBackend`:
  - RAW shared mode (RAW in effect, 1056-frame buffer, 10 ms period, cues at −36 dBFS): 200 of 200 detected; p50 99.2 ms, p95 104.0 ms, p99 104.4 ms, max 104.6 ms; 0 xruns. A second run gave p50 98.8 ms and p95 103.7 ms.
  - Default (non-RAW) shared mode: p50 138.5 ms, p95 145.6 ms. That is about 40 ms more, consistent with the OEM APO's 38 ms (F-032).

  The calibration offset (median onset minus the host time the engine published for the block that started the cue) is 82.6 ms in RAW mode and 120.9 ms in default mode. The engine's own prediction counts only the queued buffer (about 12 ms), so playhead anchors need the calibrated offset (ADR-0016, 06 §9). These numbers include the command path (up to one 10 ms period before the next callback) and the shared buffer, so they are 15–20 ms above A02's direct RAW renderer (83.7 ms p95, F-032), which timed the tone from inside the callback. The loopback measures the software path only. PB-01 (50 ms) is not met in shared mode.
- **Evidence:** A05-T13 PR; `cargo run -p sonarithm-audio --example latency --release -- --trials 200 --level -36` (and `--mode shared`); benchmarks-log row "A05 (Windows, WASAPI loopback)"
- **Evidence level / confidence:** EV-C / Moderate (software loopback, one machine)
- **Affects:** PB-01; ADR-0016; F-033; 06 §9; R-03
- **Papers:** P07

### F-103 · The musl build of release-plz cannot render any changelog; the glibc build can

- **Date:** 2026-10-21 · **Phase:** A07 · **Type:** engineering · **Status:** new
- **Statement:** Every `release-plz / dry-run` run since the release tooling landed failed at "Preview the release PR" with "Template parse error … stack limit reached", pointing at line 1, column 1 of the changelog header. The binary that `taiki-e/install-action` installs for release-plz 0.3.172 is the x86_64 musl build. On Ubuntu, `release-plz update` fails with that build and passes with the glibc build of the same version, with or without a `header` in `[changelog]`. On Windows, 0.3.173 passes. The parser under Tera (pest 2.9) refuses to start when the free stack it measures is under 64 KiB. Stack bounds are measured through `stacker`, so the musl build most likely measures too little (not traced further). `release-plz/action` installs release-plz with cargo-binstall, which picks the glibc build, so only the dry run was affected. The dry run now downloads the glibc build and checks its SHA-256.
- **Evidence:** the A07 release-plz fix PR; `release-plz update --config release-plz.toml` run under WSL Ubuntu 24.04 (glibc 2.39) with the musl and the glibc 0.3.172 builds, each with and without the header (2 × 2: both musl runs fail, both glibc runs pass); CI run 39512839937; `pest` 2.9.4 `parser_state.rs` (`REQUIRED_STACK_SPACE`)
- **Evidence level / confidence:** EV-C / Strong for the failure and the fix; the musl mechanism is inferred
- **Affects:** `release-plz.yml`, supply-chain release tools, release-process
- **Papers:** none

### F-102 · Every Score hash changes with every release, because the header records the crate versions

- **Date:** 2026-10-21 · **Phase:** A07 · **Type:** engineering · **Status:** new
- **Statement:** The Score header lists each contributing engine with its crate version (ADR-0013), and the canonical Score hash covers the header, so bumping the workspace version from 0.0.0 to 0.1.0-alpha changed the pinned Score hash and all six review snapshots of NUMISONA's encoder tests while no sound changed. Test snapshots and pinned hashes now write engine versions as `*` before hashing; render manifests and the provenance a paper cites keep the real versions, so two releases that sound the same still have different Score hashes.
- **Evidence:** A07 PR "make Score snapshots independent of the release version": a full workspace test run at version 0.1.0-alpha failed only `encoded_scores_hash_identically_on_every_platform` and `the_example_datasets_encode_as_reviewed`; both pass at both versions after the change
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** ADR-0013, testing-strategy §4, release-process (release PRs), papers that compare Score hashes across releases
- **Papers:** none yet

### F-100 · The same rows from pyarrow, pandas and polars reach Rust with different layouts and metadata, which changed the Score hash

- **Date:** 2026-10-21 · **Phase:** A07 · **Type:** engineering · **Status:** new
- **Statement:** Four rows of two float columns and a text column handed to the Python package gave two different Score hashes: pandas 3.0.6 (through pyarrow 26) exports text as `large_string` and adds a `pandas` schema-metadata entry that records the pandas version and index, while polars 2.0.0 exports `string_view` and no metadata. The data fingerprint covers types and schema metadata (03 §2), so a pandas upgrade alone would have changed every fingerprint. `read_batches` now gives in-memory Arrow one layout for text and bytes (plain arrays up to 2 GiB per batch) and keeps only `snr.*` schema metadata; a dict, a pyarrow table and record batch, a pandas and a polars DataFrame then give one Score hash.
- **Evidence:** A07-T03 PR: `the_same_values_fingerprint_alike_from_any_library` (sonarithm-data), `test_the_same_values_compile_alike_from_every_library` (pytest, five input routes)
- **Evidence level / confidence:** EV-C / Strong (measured with the library versions named; other versions may add other metadata, which is dropped the same way)
- **Affects:** ADR-0013 (determinism), 03 §2 (fingerprints), FR-004, 11 §3
- **Papers:** none yet

### F-101 · arrow-pyarrow 60 is built on PyO3 0.29, not the 0.30 that 11 §3 names

- **Date:** 2026-10-21 · **Phase:** A07 · **Type:** engineering · **Status:** new
- **Statement:** The Arrow PyCapsule import maintained with arrow-rs (`arrow-pyarrow` 60.0.0, Apache-2.0) depends on PyO3 0.29, and `pyo3-arrow` 0.20 (PyO3 0.30) is built on arrow 59, so no published crate pairs arrow 60 with PyO3 0.30. The Python package uses PyO3 0.29.3 with `arrow-pyarrow` 60, which reads any `__arrow_c_stream__` or `__arrow_c_array__` object without `unsafe` code in SONARITHM; it moves to PyO3 0.30 when arrow-pyarrow does.
- **Evidence:** crate manifests of arrow-pyarrow 60.0.0 and pyo3-arrow 0.20.0 (crates.io, 2026-10-19); `bindings/python/Cargo.toml`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 11 §3, tech stack
- **Papers:** none yet

### F-053 · The A05 render graph renders the benchmark Score at 91–93× real time on HW-01, but 44× on four E-cores, below PB-03's 50×

- **Date:** 2026-10-19 · **Phase:** A05 · **Type:** benchmark · **Status:** new
- **Statement:** The DS-006 benchmark Score (`sonarithm_render::fixtures::benchmark_score`: 60 s, 4 tracks, 10,000 notes; mallet, square, sine and triangle voices, 112 voices preallocated) renders offline on one thread at 256-frame blocks, 48 kHz:
  - criterion `pb_03/render_benchmark_score_60s_256`: 656 ms, which is 91.4× real time; the plan builds in 3.05 ms;
  - `render_speed`, median of 5 runs: 92–96× on HW-01;
  - 43–46× pinned to four E-cores (HW-01e).

  The figure on HW-01 uses 54% of the budget's time, so 12 §8 requires the CPU-limited rerun, and that rerun misses 50×. The A02 spike graph reached 361× with simpler voices (F-034). The A05 voices add envelopes with decay, a biquad per filtered voice, PolyBLEP correction and a stereo-linked true-peak limiter.

  Optimizations made while measuring, in order:
  - the limiter skips its interpolator when a coefficient bound proves the true peak is under target: 66× to 84×;
  - the mallet's partials come from a Chebyshev recurrence, and its brightness is a spectral tilt instead of a biquad: 84× to 96×;
  - voices render in runs over a scratch buffer (sine-only Score 109× to 127×).

  Replacing `f64::round` did not help. With no events, the graph runs at 899×, so voices dominate at about 10 ns per voice-sample.
- **Evidence:** A05-T12 PR; `cargo bench -p sonarithm-render --bench render`; `cargo run -p sonarithm-render --example render_speed --release`, plain and under `start /affinity F0000`
- **Evidence level / confidence:** EV-C / Strong (repeated runs, one machine)
- **Affects:** PB-03 (not declared met until a reference-class machine or further optimization, for example SIMD across voices, shows ≥ 50×); 12 §8; P07
- **Papers:** P07

### F-054 · allocation-counter replaces assert_no_alloc for the audio-thread allocation check without a licence change

- **Date:** 2026-10-19 · **Phase:** A05 · **Type:** engineering · **Status:** new
- **Statement:** `allocation-counter` 0.8.1 (MIT OR Apache-2.0, allowed by `deny.toml`) counts the allocations and frees made by the current thread inside `allocation_counter::measure`. A05-T10 uses it where the coding standards named `assert_no_alloc` (BSD-1-Clause, rejected by `deny.toml`, F-038). It reports a count instead of aborting, so a test can say which step allocated. Linking the crate installs its counting global allocator, so it is a dev-dependency of `sonarithm-render` and an optional dependency behind the `count-allocations` feature of `sonarithm-audio`, never in a library's normal dependencies or a release application; `cargo xtask check-deps` enforces this (02 §3 rule 5). Control tests show that the check fails on an allocation or a free inside the measured block, and that another thread allocating throughout a measurement is not counted. Results on HW-01 (debug builds):
  - the scripted session (play, seek, loop wraps, bus and master gain, speed, cues, a plan swap, pause and resume, stop, a 300-command flood, an 8,192-frame block) makes no allocation or free in any `Processor::process` call;
  - through the null device, 3 s of commands at 2 ms intervals: no device callback allocated;
  - the `soak` example (release build with the feature): no allocating callback in 769,982 device and null-device callbacks over five 10-minute runs (F-055).

  Limit: the device check measures the engine's part of each callback (`Callback::fill`), not the backend's own code around it (cpal's or the `wasapi` crate's buffer calls).
- **Evidence:** A05-T10 PR; `cargo test -p sonarithm-render --test no_alloc`; `cargo test -p sonarithm-audio --features count-allocations --test no_alloc_device`; `cargo deny check`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** coding-standards §11.5; testing-strategy §8 and §9.3; ci-cd `no-alloc` job; 02 §3 rule 5; F-038 (resolved without an allow-list change; coordinator approval 2026-10-19)
- **Papers:** none yet

### F-055 · Ten-minute device soaks on HW-01 show no underrun and no allocating callback; HW-01 cannot run 128-frame device buffers, and the render takes at most 14% of a 128-frame block

- **Date:** 2026-10-19 · **Phase:** A05 · **Type:** benchmark · **Status:** new
- **Statement:** The `soak` example (release build with `count-allocations`) looped the DS-006 benchmark Score for 10 minutes per configuration on HW-01 at 48 kHz. The master was at −120 dB, so the runs were silent; the render does the same work at any level.

  | Configuration | Callbacks | Underruns | Late callbacks | Allocating callbacks |
  |---|---|---|---|---|
  | WASAPI RAW shared, 480-frame period, 1056-frame buffer | 60,002 | 0 | 0 | 0 |
  | cpal 0.18.2, 128 frames requested, 480 granted | 60,001 | not reported (see below) | 0 | 0 |
  | WASAPI exclusive, the device's minimum period of 144 frames | 200,031 | 0 | 20,396 | 0 |
  | Null device, 128 frames, real-time priority (HW-01) | 224,971 | 194 missed deadlines (0.09%) | — | 0 |
  | Null device, 128 frames, real-time priority (HW-01e) | 224,977 | 153 missed deadlines (0.07%) | — | 0 |

  Per-block render time (`block_times` example, playback graph, 128-frame blocks, 22,500 blocks per run, three runs):
  - HW-01: p50 30 µs, p99 50–52 µs, p99.9 106–120 µs, max 229–382 µs, which is at most 14% of the block's 2,667 µs;
  - HW-01e (four E-cores, normal priority): p50 54 µs, p99 98–103 µs, p99.9 214–291 µs; single blocks reached 1.9, 2.2 and 9.0 ms.

  What the evidence does not show:
  - **No 128-frame device buffer on HW-01.** Shared mode runs at the engine's 480-frame period whatever is requested. Exclusive mode's minimum period is 144 frames, but the Realtek driver queues about 100 ms there (F-051), so that run does not test a 3 ms deadline either.
  - **cpal reports no output underruns on Windows.** cpal 0.18.2's WASAPI host raises `Xrun` only for input streams (the data-discontinuity flag in `process_input`), so its late-callback count is the only evidence for that run. The WASAPI backend counts underruns itself: in shared mode, an empty buffer when the engine asks for more; in exclusive mode, the device clock passing the frames written.
  - **Exclusive mode's late callbacks are the event clustering of F-051.** The driver signals two or three events per hardware period, so some gaps between fills exceed 1.5 periods while the queue never runs dry.
  - **The null device's misses are mostly its timer.** It counts an underrun when a block is ready more than one period after the device asked for it. The same paced loop with no rendering at all, at the same priority, missed 23 of 44,997 deadlines in 120 s (0.05%), and its worst wake-up was 3.4 ms late. The render's worst block on HW-01 is 382 µs. So most misses come from the OS timer's wake-up latency, and a few from the render shrinking the slack. Hardware devices wake their thread by interrupt, not by a sleep timer.
- **Evidence:** A05-T10 PR; `cargo run -p sonarithm-audio --example soak --release --features count-allocations -- --backend <backend> --seconds 600`; `cargo run -p sonarithm-render --example block_times --release`; HW-01e runs pinned with `ProcessorAffinity = 0xF0000`; the timer-only loop was a throwaway program (the null device's loop without `fill`), not committed
- **Evidence level / confidence:** EV-C / Moderate (one run per configuration, one machine, no 128-frame device buffer)
- **Affects:** PB-02 (not declared met at 128 frames: HW-01's driver offers no 128-frame period, F-030; 0 underruns at the periods it offers; TODO(verify) on a device with 128-frame periods); testing-strategy §9.3; 06 §12; the null device's underrun model
- **Papers:** P07

### F-056 · The A05 render engine's golden cases are bit-identical on Linux, Windows and macOS CI runners, including AArch64

- **Date:** 2026-10-21 · **Phase:** A05 · **Type:** benchmark · **Status:** new
- **Statement:** `cargo xtask golden --compare` compared the Windows (CI-WIN, x86-64) and macOS (CI-MAC, AArch64) renders of the six golden cases with the Linux (CI-LNX) renders. Every case was identical: peak and RMS residual at the comparison's −240 dBFS floor, ΔLUFS 0.0000. The cases are the DS-006 benchmark Score (10 s), glide sweeps, every earcon kind, taps and short notes, a limiter stress chord and an ISO 226 compensation sweep. They exercise every A05 voice, the master limiter and seeded noise. This extends F-039 from the A02 spike to the shipped render path: the polynomial sine, plan-time `libm` and basic IEEE 754 arithmetic keep renders portable.
- **Evidence:** [#178](https://github.com/DuhItzAniket/SONARITHM/pull/178), `golden-compare` job of CI run 39509526921 (step summary table); `golden` jobs on ubuntu, windows and macos in the same run
- **Evidence level / confidence:** EV-C / Strong (three OSes, two architectures, six cases)
- **Affects:** PB-06 (met); NFR-03; ADR-0013; OD-08 (hashes are enough as references)
- **Papers:** P07

### F-114 · The replication gallery reproduces every stated pitch, timing and count of four published designs, except short ramps and broadband clicks

- **Date:** 2026-10-21 · **Phase:** A08 · **Type:** engineering · **Status:** new
- **Statement:** From committed specs, SONARITHM renders 49 replication-gallery items whose stated parameters match the published designs: Smith & Walker (2005) as 20 sine tones of 0.5 s at 193.40–1927.63 Hz (the exact image of $10–$84 under $ = 0.0765·f^0.9256), 10 hour clicks and static or dynamic triangle references; Nees & Walker (2008) as 11, 21, 41 and 81 tones of 125 ms at 98.00–1975.53 Hz over 10.125 s; Tucker Brown et al. (2022) as 1000 tones of 0.2 s every 0.01 s at 440–880 Hz over 10.19 s, at SNRs within 3% of nominal; and nine imported Erie specs. Two published details cannot be reproduced with spec v0.1 and the A05 renderer: note ramps are min(40 ms, 25% of the note) and at least 5 ms (SDR-22), so Nees & Walker's 10 ms ramps become 31.25 ms; and there is no noise source, so Smith & Walker's 10 ms broadband clicks become 10 ms square-wave notes at 3 kHz. Their piano is a mallet timbre.
- **Evidence:** A08-T02 PR; `replication/*/manifests.json` (track summaries from the Score) and each group's README; `cargo xtask replication`; `sonarithm_dsp::env::note_ramp`
- **Evidence level / confidence:** EV-C / Strong for the reproduced values; the published values are EV-L (F-110 to F-112)
- **Affects:** CL-04; SDR-16, SDR-22, SDR-29; candidate spec minor version (envelope settings) and a noise or click source in the DSP; P01 §6.1
- **Papers:** P01

### F-115 · Exporting the replication gallery end to end runs at about 130× real time on one thread of the development laptop and 70× on four E-cores

- **Date:** 2026-10-21 · **Phase:** A08 · **Type:** benchmark · **Status:** new
- **Statement:** Compiling and exporting the 49 replication-gallery specs one at a time on one thread (CSV load, encoding, render at 48 kHz in 256-frame blocks, 24-bit WAV, EBU R128 and true-peak metering, manifest) took 3.37 s for 443.8 s of audio on HW-01, a median real-time factor of 131.7× (130.5–132.3 over 5 runs), and 70.9× (70.3–71.3) pinned to four E-cores. Compiles took under 1.5 ms per spec; the export dominates. Dense scores are slower: the Tucker Brown curves (1000 overlapping 0.2 s notes, about 20 sounding at once) export at 89× and 45×, the sparser Smith & Walker and Nees & Walker items at about 205× and 122×. On the code before A05's voice optimizations (#178) the same runs gave 99.5× and 55.4×.
- **Evidence:** A08-T04 PR; `cargo run --release -p xtask -- replication --timings` at `0103de8` (on `2af548f`); raw tables `docs/research-paper/benchmarks/a08-replication-timings/`; [benchmarks log](benchmarks-log.md) "A08 (replication gallery, end to end)"; Windows 11 10.0.26300, AC, Balanced plan, Rust 1.99.0, release, no compiler running
- **Evidence level / confidence:** EV-C / Moderate (one machine; HW-01e is a stand-in for the reference laptop, 12 §8)
- **Affects:** CL-12 (offline speed part), PB-03 context (F-053), P01 §6.2, P07
- **Papers:** P01, P07

### F-116 · The 49 replication-gallery renders are byte-identical on Windows, Linux and macOS (AArch64)

- **Date:** 2026-10-21 · **Phase:** A08 · **Type:** benchmark · **Status:** new
- **Statement:** For every replication-gallery spec, the 24-bit WAV export, its loudness figures and the Score hash with engine versions written as `*` are identical on CI-WIN, CI-LNX and CI-MAC: the xtask test `the_replication_gallery_renders_reproducibly` compares each with the committed record on all three runners. The null-test residual between platforms is therefore −∞ dBFS and the loudness difference zero, stronger than ADR-0013's budget (≤ −90 dBFS, LUFS Δ ≤ 0.1), across 49 specs that cover four published designs, four instruments, overlapping voices and an imported grammar. It extends the A02 spike's result (F-039) from one benchmark Score to the gallery.
- **Evidence:** A08-T02 PR's CI runs (`clippy and test` on ubuntu-latest, windows-latest and macos-latest, for example run 39508775101); `replication/*/manifests.json`. A05's six golden cases are byte-identical across the same runners too (F-056)
- **Evidence level / confidence:** EV-C / Strong (three platforms and two CPU architectures; CI virtual machines, no audio devices involved)
- **Affects:** CL-02, CL-03, ADR-0013, NFR-03; P01 §6.2
- **Papers:** P01, P07

### F-120 · Agent sessions closed 69 of the 78 Stage A phase tasks in about 55 hours, and the nine still open all wait on the owner

- **Date:** 2026-10-21 · **Phase:** Stage B planning · **Type:** engineering · **Status:** new
- **Statement:** Between 2026-10-18 19:09 and 2026-10-21 02:11 UTC (about 55 hours), agent sessions closed 69 of the 78 Stage A phase issues (milestones A01–A08); the baseline roadmap planned Stage A for November 2026 to February 2027. In the same period 89 pull requests were merged (2026-10-18 18:24 to 2026-10-21 02:40 UTC), and 63 of the commits on `main` are dated 2026-10-19. The nine open issues all wait on the owner: A02-T01 and A02-T05 to T08 (manual walkthroughs and measurements on other OSes, the gate sign-off), A05-T13 (the cable test), A07-T08 and A08-T06 (the release go-aheads) and A08-T05 (the paper submission). An issue's close time is when its PR merged, not how long the work took.
- **Evidence:** `gh issue list --state all --search "label:stage/a"` (creation and close times, milestones); `gh pr list --state merged`; `git log --format=%ad --date=short` on `main` at 6bf7dcd; the Stage B planning PR
- **Evidence level / confidence:** EV-C / Moderate (complete counts from GitHub, one project and one owner; close times measure merges, not effort)
- **Affects:** the Stage B re-estimate (roadmap §3, implementation plan §3.1); R-24, R-26, R-27; OD-15, OD-17
- **Papers:** P02 (AI-usage disclosure and development history)

### F-130 · ICU4X 2.3 and V8's Intl print the same digits for 24 shared message cases once Rust rounds half-expand from the shortest round-trip digits

- **Date:** 2026-10-21 · **Phase:** B02 · **Type:** engineering · **Status:** new
- **Statement:** With numbers formatted by ICU4X 2.3 (`icu_decimal`, `fixed_decimal` from shortest round-trip digits, half-expand rounding, at most three fraction digits by default) and plural forms chosen from the value rounded the same way, `fluent-bundle` 0.16 renders all 24 cases of the Rust–TypeScript contract exactly as `@fluent/bundle` 0.19.1 over V8's `Intl` in Node 25.9 does, including `61.005` at two fraction digits (`61.01`), `1.0004` at two digits selecting the singular (`1 degree Celsius`), Indian grouping (`12,34,567`) and the pseudo-locale. Without the pre-rounding, fluent-rs picks plural forms from the unrounded value and the minimum fraction digits only, so `1.0004` would read "1 degrees".
- **Evidence:** `crates/sonarithm-i18n/tests/contract.rs` and `packages/i18n/test/contract.test.ts` on `tests/fixtures/contract.json`, both passing on HW-01 (Windows 11, Rust 1.99.0, Node 25.9.0); the frontend CI job runs the TypeScript half on Node 24; fluent-bundle 0.16.0 `PluralOperands` from `FluentNumber` (source); PR for B02-T08 ([#207](https://github.com/DuhItzAniket/SONARITHM/issues/207))
- **Evidence level / confidence:** EV-C / Moderate (24 cases in four English locales; CLDR versions in ICU4X and V8 can drift, which the contract test would catch)
- **Affects:** NFR-09, A11Y-12, DL-P12 (one value, one formatter); 12 §5
- **Papers:** none yet

### F-131 · The generated OKLCH tokens meet every design-language contrast pair in four themes; two light signals stay below 4.5:1 for text

- **Date:** 2026-10-25 · **Phase:** B02 · **Type:** accessibility · **Status:** new
- **Statement:** All 156 pairs of design-language §5.3 pass WCAG 2.2: 39 pairs in each of the dark, light, high-contrast dark and high-contrast light themes, computed from the 8-bit sRGB colours a browser renders for the emitted OKLCH values. The lowest text ratio is 5.42:1 (light `text-3` on `surface-2`). The lowest non-text ratio is 3.03:1 (dark `border-strong` on `surface-3`, at the limit, as the baseline arithmetic predicted). No high-contrast pair is lower than its standard-theme pair. Seven recipe colours (light accent and focus, high-contrast dark warning and error, high-contrast light accent, warning and ok) were outside sRGB and were gamut-mapped with the CSS Color 4 algorithm, losing up to 0.022 chroma (high-contrast light accent, 0.095 to 0.0731). Light `signal-warning` (3.55–4.44:1) and light `signal-ok` on `surface-2` and `surface-3` (3.89–4.31:1) pass 3:1 as marks but not 4.5:1 as text; the baseline predicted only the warning case.
- **Evidence:** `packages/ui/src/generated/tokens.json` (the pair list with ratios) and `packages/ui/test/tokens.test.ts`, which recomputes every ratio from the emitted CSS; the OKLab conversion matches the published OKLCH of the sRGB primaries to 1e-4 (`packages/ui/test/color.test.ts`); Node 25.9 on HW-01 and Node 24 in CI; PR for B02-T01 ([#200](https://github.com/DuhItzAniket/SONARITHM/issues/200))
- **Evidence level / confidence:** EV-C / Strong for the ratios (deterministic arithmetic on the rendered colours); not a perceptual validation, which is B02-T09's design review and the owner's forced-colours checks per webview
- **Affects:** A11Y-25, FR-117, DL-X07; design-language §5.2–§5.3 (signal text uses `text-1` with an icon for warning and success in the light theme)
- **Papers:** none yet

### F-132 · IBM Plex needs no tnum feature: its default figures are tabular, the same width in every bundled weight, and every weight has a slashed zero

- **Date:** 2026-10-25 · **Phase:** B02 · **Type:** engineering · **Status:** new
- **Statement:** IBM Plex Sans 3.005 and IBM Plex Mono 2.005 (WOFF2, weights 400, 500 and 600) have no `tnum` or `pnum` feature in GSUB. Their default digits are already tabular: each of 0–9 is 600 font units wide in all six files, so digits keep the same width across weights too. Every file has `zero` (slashed zero; Sans's default zero is plain, Mono's is dotted) and `lnum`. The `onum` feature also exists, so oldstyle figures stay out of the CSS. Rendered in Chromium with the bundled files at 18 px, `1111.11`, `8888.88` and `0000.00` have identical widths with default and with tabular figures in every weight. The system sans-serif fallback measured 59.7 and 65.1 px for the first two, so bundling is what keeps readouts from jittering.
- **Evidence:** `packages/ui/test/fonts.test.ts` (`dl_x10 every weight has tabular figures and a slashed zero`, reading GSUB, cmap and hmtx from each WOFF2 with `packages/ui/tokens/woff2.ts`); the font test page `packages/ui/font-test/index.html` measured in the Claude desktop app's Chromium pane on HW-01; PR for B02-T02 ([#201](https://github.com/DuhItzAniket/SONARITHM/issues/201))
- **Evidence level / confidence:** EV-C / Strong (direct reading of the font tables; one rendering engine checked, so WebKit renders are the owner's check with the forced-colours item)
- **Affects:** DL-P04, DL-X10, A11Y-25; design-language §7.1 and §14 (closes the Plex `tnum` and `zero` gap of research notes 05 §8)
- **Papers:** none yet

### F-133 · IBM's Plex npm packages send install telemetry, and pnpm 12 fails the install when their script is blocked

- **Date:** 2026-10-25 · **Phase:** B02 · **Type:** engineering · **Status:** new
- **Statement:** `@ibm/plex-sans` 1.1.0 and `@ibm/plex-mono` 2.5.0 depend on `@ibm/telemetry-js` and run `ibmtelemetry --config=telemetry.yml` as a `postinstall` script, which reports to `https://www-api.ibm.com/ibm-telemetry/v1/metrics`. pnpm 12.14 blocked the script, but `pnpm install` then exited with `ERR_PNPM_IGNORED_BUILDS`, which would fail CI. SONARITHM therefore bundles the six WOFF2 files, unmodified, with their upstream SHA-256 recorded and tested, and does not depend on the packages. Updates use `npm pack`, which runs no scripts.
- **Evidence:** the packages' `package.json` (`scripts.postinstall`, `dependencies`) and `telemetry.yml` as installed on 2026-10-25; the pnpm 12.14.0 install output; `packages/ui/fonts/README.md`
- **Evidence level / confidence:** EV-C / Strong (observed directly)
- **Affects:** ADR-0012 (no telemetry without consent), AGENTS rule 9; the supply-chain policy's npm checks (an install-script review belongs next to the licence check)
- **Papers:** none yet

### F-134 · Exact per-run voice loops render the benchmark Score at 60× real time on four E-cores, so PB-03 is met with bit-identical output

- **Date:** 2026-10-25 · **Phase:** B (A05 follow-up, #185) · **Type:** benchmark · **Status:** new
- **Statement:** Timing each DSP primitive on HW-01e put the DS-006 render's cost in three places:
  - the polynomial sine (`sine_turns`, about 9 ns per call on an E-core), which the mallet calls twice per sample and every attack and release ramp once;
  - the biquad's chain of dependent operations (6.7 ns per sample);
  - per-sample dispatch in the oscillator and the envelope.

  Three changes compute the same IEEE operations per sample, so the output is unchanged:
  - `sine_turns_unit`: the same polynomial with a one-comparison reduction for turns in [0, 1.5), the range of oscillator phases and envelope ramps;
  - the oscillator and the mallet compute a chunk of phases first, then the waveform for all of them, which the compiler can vectorize; the envelope works a stage at a time;
  - filtered voices generate and filter in one loop, so the oscillator's arithmetic overlaps the filter's chain.

  The 60 s benchmark render hashes to the A05 value at 256- and 61-frame blocks. Each A/B alternated the A05 and new binaries on the same machine, which another build session was using at the time:
  - `render_speed` on HW-01e: 40–41× → 59–64× (three rounds);
  - criterion `pb_03/render_benchmark_score_60s_256` on HW-01e: 1.51–1.55 s → 0.99 s (39–40× → 60×);
  - HW-01: 72× → 107× (`render_speed`) and 974 → 689 ms (criterion).

  Per-primitive costs on an E-core: mallet partials 22.7 → 14.9 ns per sample, envelope ramp 8.0 → 4.7 ns, square oscillator with biquad and gain 11.9 → 7.1 ns. No SIMD intrinsics or `unsafe` were needed, so the render graph's design is unchanged.
- **Evidence:** `crates/sonarithm-render/tests/render_identity.rs` (`the_benchmark_render_is_bit_identical_to_the_a05_graph`: FNV-1a 4290137234021000538 over the 60 s render); the bit-for-bit unit tests `sine_turns_unit_matches_sine_turns_bit_for_bit`, `fills_match_the_per_sample_oscillator_bit_for_bit`, `apply_matches_next_level_bit_for_bit` and `the_mallet_fill_matches_its_per_sample_path_bit_for_bit`; `render_speed` and the criterion bench under `start /affinity F0000`; PR for [#185](https://github.com/DuhItzAniket/SONARITHM/issues/185)
- **Evidence level / confidence:** EV-C / Moderate (one machine, under a background load that slowed both sides of each A/B: the A05 binary measured 40–41× here against 43–46× in A05's runs)
- **Affects:** PB-03 (met on HW-01e; the A05 waiver is closed), 12 §8, F-053, ADR-0013 (unchanged output), NFR-01
- **Papers:** P07

### F-140 · A05's `Player` cannot move between threads, so the app core owns the thread that drives it

- **Date:** 2026-10-21 · **Phase:** B01 · **Type:** engineering · **Status:** new
- **Statement:** `sonarithm_audio::Stream` keeps the device stream as a `Box<dyn Any>` without `Send`, because cpal streams are not `Send` on every OS, so `Player<B>` is not `Send` either. A host cannot keep the player inside shared state (Tauri's managed state needs `Send + Sync`). `sonarithm-app` therefore creates the player on its own control thread, which ticks it every 10 ms and answers transport commands over a channel; `App` itself is `Send` and holds only the channel. The same thread follows the playhead, stops at the end of the Score, and turns device changes into events, so a host never polls. ADR-0017 §1 records the design.
- **Evidence:** `crates/sonarithm-audio/src/backend.rs` (`Stream::_keep`); `crates/sonarithm-app/src/transport.rs`; the B01-T01 scenarios on the null device (`device_loss_pauses_at_the_same_position`, `playback_stops_at_the_end_and_reports_it`)
- **Evidence level / confidence:** EV-C / Strong (a compile-time property, checked by the scenarios)
- **Affects:** ADR-0017 §1; 09 §1; B01-T03 (the Tauri host keeps `App` behind one lock)
- **Papers:** none yet

### F-141 · Reading an embedded Parquet member in place cuts the peak memory of opening it by 1.6 times the member's size

- **Date:** 2026-10-21 · **Phase:** B05 · **Type:** engineering · **Status:** new
- **Statement:** RFC-0002's condition B asks that a project's embedded data not be held twice in memory. Reading a 200,000-row, two-column Parquet member (2.5 MB, Snappy, values that do not compress) in place from the stored ZIP member peaks at 9.0 MB of heap; reading the member into a buffer and decoding that peaks at 12.9 MB, 3.9 MB more, because the buffered path holds the member and a copy of it while decoding. The in-place path reads only the footer and each page header with positional reads (the structural check of #146 now streams page headers instead of loading each column chunk), so the default 2 GiB data limit stands.
- **Evidence:** `crates/sonarithm-app/tests/project_memory.rs` (`rfc_0002_condition_b_embedded_data_is_read_in_place`, `allocation_counter::measure` peaks) on HW-01 (Windows 11, Rust 1.99.0, debug build); `sonarithm_data::read_parquet_at`, `columnar::check_pages`
- **Evidence level / confidence:** EV-C / Moderate (one data shape on one machine; the saving grows with the member's size, the decoded table dominates either way)
- **Affects:** RFC-0002 §6, ADR-0018; NFR-11; the data limits of A04 (`Limits::DEFAULT`)
- **Papers:** none yet

### F-142 · Registering AUDAXIS changes every Score's header, so the app's Scores differ from the CLI's until AUDAXIS is a default engine

- **Date:** 2026-10-21 · **Phase:** B03 · **Type:** engineering · **Status:** new
- **Statement:** The navigation tree that announcements describe exists only when AUDAXIS is registered with the compiler. The facade registers only NUMISONA by default, so B03-T07 adds an opt-in (`Builder::with_navigation`) that the app core uses. With AUDAXIS registered, a spec without `context` still compiles to a different Score: the header lists `audaxis` among the engines and `spatial` among the shapers (stereo placement, B03-T11), so the Score hash changes, while the data events stay the same. The same spec therefore hashes differently in the desktop app and in the CLI or Python until B03 makes AUDAXIS a default engine of the facade.
- **Evidence:** `crates/sonarithm/tests/facade.rs` (`navigation_builds_the_tree_beside_the_score`); the two Score headers compared on HW-01
- **Evidence level / confidence:** EV-C / Strong (deterministic)
- **Affects:** ADR-0013 (provenance: a render manifest names the Score hash); 05 §8; B03 (making AUDAXIS a default engine), A07 parity between the CLI, Python and the app
- **Papers:** none yet

### F-143 · On the monitoring bed, event salience shows as a spectral-centroid rise of 39 %, 51 % and 97 % at constant level

- **Date:** 2026-10-25 · **Phase:** B06 · **Type:** engineering · **Status:** new
- **Statement:** The B06-T04 bed signals events by brightness, not level (sound-design §10.2, SDR-35). In the golden render of `monitoring-soundscape` (a 10 s triangle bed at A3 with events of low, medium and high salience at 1.5 s, 4 s and 7 s), the per-second spectral centroid is 272 Hz in the first second, rises to 378 Hz, 412 Hz and 538 Hz in the seconds of the three events (39 %, 51 % and 97 % above the first second), and falls back to 284–320 Hz between them, while the bed's gain stays at 0 dB throughout. Whether these steps are noticeable, and calm enough, in a dual task is H-09's question (EXP-008), not this measurement's.
- **Evidence:** `tests/golden/monitoring-soundscape/case.json` (reference rendered on HW-01, identical at block sizes 64, 256 and 1024); `crates/engines/sonarithm-sonotrace/src/monitor/tests.rs` (`sdr_35_salience_changes_brightness_not_level`)
- **Evidence level / confidence:** EV-C / Strong for the acoustic measurement; none yet for perception
- **Affects:** SDR-35, H-09, sound-design §10, HP-11 (listening check)
- **Papers:** none yet

### F-144 · A 1 kHz stream played live for an hour keeps memory flat at about 26 MiB and loses no rows; a full window compiles in 8.2 ms

- **Date:** 2026-10-25 · **Phase:** B06 · **Type:** engineering · **Status:** new
- **Statement:** The B06-T07 soak plays a synthetic 1 kHz stream live through the app core for an hour (3,600 s): a `tail` stream of a file written in 10 ms bursts, a monitoring spec with a glide over the newest 10 s, compiled about once a second and swapped in while playing on the timer-driven null device. Resident memory rises while the stream fills its 100,000 rows and then stays flat: peak 26.1 MiB from 900 s to 1,800 s and 26.2 MiB after (PB-11's bound: 10 % + 8 MiB). 3,601,204 rows were written and all were received, none invalid. After the warm-up the timeline was at most 0.56 s behind the data and the playhead at most 2.04 s behind the timeline, playing throughout. Compiling a full 10 s window (10,000 rows) takes 8.2 ms median and 10.0 ms at most, so whole-window encoding keeps up with room to spare (B06-T03's open question). The null device counted 148 late blocks over the hour; they are timer misses of a software device under other load (F-055 saw 153–194 per 10 min at 128 frames), not PB-11's device underruns, which need a real device (owner step).
- **Evidence:** `cargo run -p sonarithm-app --example stream_soak --release -- --seconds 3600 --strict` on HW-01 (Windows 11, Rust 1.99.0), release build; three full `cargo xtask ci` runs of other branches ran during the hour, and the late blocks cluster in them (up to 54 per 5 minutes, against 0 to 4 when the machine was otherwise idle); the samples every 10 s and the verdict in [benchmarks/b06-stream-soak](benchmarks/b06-stream-soak/); the benchmarks log row "B06 (1-hour stream)"
- **Evidence level / confidence:** EV-C / Moderate (one run on one machine, the null device; the device run is pending)
- **Affects:** PB-11, NFR-01, FR-005; 07 SONOTRACE (no `encode_incremental`); B06-T07
- **Papers:** none yet

### F-150 · Stage B's Rust lane closed 21 of its 23 tasks on two calendar days, about four to five tasks per session-day

- **Date:** 2026-10-26 · **Phase:** Stage C planning · **Type:** engineering · **Status:** new
- **Statement:** After the Stage B planning PR merged on 2026-10-21, agent sessions closed 21 of the 23 Lane R issues: 13 between 03:59 and 07:19 UTC on 2026-10-21 and 8 between 15:07 and 20:31 UTC on 2026-10-25, with two or three sessions working at once (the worklogs of 2026-10-21 and 2026-10-25: AUDAXIS with the catalogues, the app core with SONOTRACE, then the resumed Rust lane beside design tokens and a render-speed session). The two open Lane R tasks are B03-T08 (profiles) and B06-T07, a one-hour stream soak that waits until the shared laptop is free. None of the 37 Lane U tasks has started, because Gate U (HP-01, HP-04) is still closed. As with F-120, a close time is when the task's PR merged, not how long the work took.
- **Evidence:** `gh issue list --state closed --label stage/b` (close times; #185 excluded as a carry-over issue); `git log` on `main` at 35fa8d4; the worklogs of those days; the Stage C planning PR
- **Evidence level / confidence:** EV-C / Moderate (complete counts from GitHub; merges, not effort; sessions overlapped)
- **Affects:** the Stage C re-estimate (roadmap §4, implementation plan §4.1); R-24, R-27, R-30; OD-20
- **Papers:** P02 (development history)

### F-160 · No pure-Rust PDF parser on crates.io fitted an engine crate's constraints, so PLOTSONA reads PDF objects itself

- **Date:** 2026-10-26 · **Phase:** C01 · **Type:** engineering · **Status:** new
- **Statement:** Of the two maintained pure-Rust PDF parsers checked for PLOTSONA's vector-PDF tier on 2026-10-26, `lopdf` 0.46.0 (MIT, MSRV 1.88) has non-optional `aes`, `cbc`, `md-5`, `rand`, `getrandom` and `log` dependencies, mostly for decryption, and `getrandom` needs an extra feature on `wasm32-unknown-unknown`; `hayro-syntax` 0.8.0 (`Apache-2.0 OR MIT`, few dependencies) declares MSRV 1.92, above the core MSRV of 1.88. Neither fits an engine crate that must build for wasm32 at MSRV 1.88 and refuses encrypted files anyway, so C01-T08 reads PDF objects, object streams and `FlateDecode` itself, on `flate2`, with its own budgets and fuzz target.
- **Evidence:** crates.io API (`/api/v1/crates/lopdf/0.46.0/dependencies`, `/api/v1/crates/hayro-syntax`), 2026-10-26; the C01-T02 table in [supply-chain-and-licensing.md](../engineering/supply-chain-and-licensing.md#c01-plotsonas-parsers-and-corpus-tools-c01-t02-checked-2026-10-26)
- **Evidence level / confidence:** EV-C / Strong (declared metadata, checked directly)
- **Affects:** C01-T08, R-29 (untrusted chart parsers); revisit when the core MSRV reaches 1.92 (hayro-syntax would then replace the own reader)
- **Papers:** none yet

### F-161 · Chart writers cache categories with a different type from their cells, so a chart cache is not a reliable type signal

- **Date:** 2026-10-26 · **Phase:** C01 · **Type:** engineering · **Status:** new
- **Statement:** In charts written by XlsxWriter 3.3.0, text categories that look numeric (the strings `"0"` to `"19"`) are cached as numbers (`c:numCache`, format `General`) while the cells hold text, and date categories on a date axis (`c:dateAx`) are cached as serial numbers with format `General` rather than a date format. PLOTSONA therefore compares a cache with its workbook by value, not by storage type, and treats numeric categories on a date axis as dates; with both rules, all 22 Office charts of the C01 corpus extract with zero error and no stale-cache warning.
- **Evidence:** `crates/engines/sonarithm-plotsona/tests/corpus/office/xlsx-area.xlsx` and `xlsx-date-line.xlsx` (`xl/charts/chart1.xml` against `xl/worksheets/sheet1.xml`); `office::tests::corpus_charts_extract_with_zero_error`; the C01-T05 PR
- **Evidence level / confidence:** EV-C / Strong for these files; other writers (Excel, LibreOffice) not yet checked, TODO(verify) with real Office files in C01-T11
- **Affects:** C01-T05, C01-T11, DS-007
- **Papers:** none yet

### F-162 · plotly.py 6 writes NumPy data as base64 typed arrays and ships prototype traces in every figure's template

- **Date:** 2026-10-26 · **Phase:** C01 · **Type:** engineering · **Status:** new
- **Statement:** `fig.to_json()` in plotly 6.7.0 encodes NumPy arrays as `{"dtype": "f8", "bdata": "<base64>"}` (little-endian; `i4`, `f4` and the other widths likewise) instead of JSON arrays, and the default template puts prototype traces under `layout.template.data` (about 10 KB per figure). A static reader that expects JSON arrays reads no values from such figures, and one that scans for any `data` array reads the prototypes as series. PLOTSONA decodes typed arrays and reads only the figure's top-level `data`; all 7 Plotly charts of the C01 corpus, one with typed arrays, extract with zero error.
- **Evidence:** plotly.py 6.7.0 output (`go.Figure([go.Scatter(x=np.arange(4), …)]).to_json()`, 2026-10-26); `crates/engines/sonarithm-plotsona/tests/corpus/chartjson/plotly-scatter.json`; `chartjson::tests::corpus_charts_extract_with_zero_error`, `plotly_templates_are_never_read_as_traces`; the C01-T06 PR
- **Evidence level / confidence:** EV-C / Strong for plotly.py 6.7.0; other Plotly writers (R, Julia, plotly.js's own export) not checked, TODO(verify)
- **Affects:** C01-T06, C01-T11, DS-007, notes/06 §6 (errata)
- **Papers:** none yet

### F-163 · Calibrated SVG extraction reads Vega-Lite, Plotly and D3 renders within 0.15 % of the largest value, limited by half-pixel tick offsets

- **Date:** 2026-10-26 · **Phase:** C01 · **Type:** benchmark · **Status:** new
- **Statement:** On 12 SVG renders of DS-001 to DS-004 (line, bar, scatter, area and pie charts; Vega-Lite through vl-convert 1.9.0, Plotly through Kaleido 1.5.0, D3 7.9.0 in jsdom), PLOTSONA's SVG tier recovered every series with a worst absolute error of 0.147 % of the chart's largest value (Vega-Lite area); Plotly renders were within 0.002 %, bars and pies within 0.0003 %. The Vega-Lite and D3 errors, about 0.1 %, are a constant half-pixel shift: both draw tick lines offset by 0.5 units for crisp edges (d3-axis's offset when the device pixel ratio is 1), and labels are snapped to those lines. All are well inside the C01 target of 0.5 %.
- **Evidence:** `svg::tests::corpus_charts_extract_within_half_a_percent` (prints per-chart errors); `crates/engines/sonarithm-plotsona/tests/corpus/svg/`; the C01-T07 PR
- **Evidence level / confidence:** EV-C / Strong for these renders; renders at other sizes, other libraries and hand-made SVGs not measured; benchmarks-log row pending with C01-T11's harness
- **Affects:** C01-T07, C01-T11, DS-007, 10 §3 (tier 2 "near-exact")
- **Papers:** none yet

### F-164 · Vega's SVG export labels each mark with its data values for assistive technology

- **Date:** 2026-10-26 · **Phase:** C01 · **Type:** accessibility · **Status:** new
- **Statement:** SVGs exported by Vega 6 through vl-convert 1.9.0 carry an `aria-label` on every data mark, such as `"month: Jan; rain: 99.2; region: north"`, with the values as Vega formats them, beside `role="graphics-symbol"`. A chart file can therefore hold its values twice: in geometry (tier 2) and in text written for screen readers. PLOTSONA's SVG tier reads only the geometry; reading such labels would be a separate, exact-but-formatted path (values rounded by the format, field names from the spec), which needs a decision before use.
- **Evidence:** `crates/engines/sonarithm-plotsona/tests/corpus/svg/vl-line.svg` and the other Vega-Lite SVGs
- **Evidence level / confidence:** EV-C / Strong for vl-convert 1.9.0; other Vega renderers not checked
- **Affects:** C01-T07; a possible later extractor (open question, not filed as an OD yet); A11Y research on chart exports
- **Papers:** none yet

### F-165 · Chart PDF exporters split words into separate text showings, so labels must be rejoined before they can be read

- **Date:** 2026-10-26 · **Phase:** C01 · **Type:** engineering · **Status:** new
- **Statement:** In the 9 corpus PDFs, vl-convert 1.9.0 (through svg2pdf) writes every glyph of a tick label in its own `BT … ET` block with its own text matrix, and Kaleido 1.5.0 (Chrome's Skia) splits labels at kerning pairs (`<0029> Tj 6.6 0 Td <00480045> Tj` for "Feb"). Read showing by showing, "apple" becomes five one-letter labels and "Feb" becomes "F" and "eb", so no axis or legend is found. Joining a showing to the previous one when it starts within 0.6 em after it on the same baseline (0.2 em across) restores every label, and with it all 9 charts, within 0.147 % of the largest value, the same accuracy as the SVG renders of the same charts (F-163).
- **Evidence:** `crates/engines/sonarithm-plotsona/tests/corpus/pdf/`; `pdf::tests::corpus_charts_extract_within_half_a_percent`; the C01-T08 PR
- **Evidence level / confidence:** EV-C / Strong for these two exporters; other PDF producers (matplotlib, Office, LaTeX) not yet checked, TODO(verify) in C01-T11
- **Affects:** C01-T08, C01-T11, C02 (OCR-free tick reading in vector PDFs)
- **Papers:** none yet

### F-168 · A chart page's `Date.UTC` with an out-of-range argument overflowed the literal reader

- **Date:** 2026-10-27 · **Phase:** C01 · **Type:** engineering (security) · **Status:** new
- **Statement:** The nightly `html_page` fuzz target (run 40289971584) found a 645-byte page whose Highcharts options call `Date.UTC(1013, -5666…6)` with a 77-digit month. PLOTSONA's script-free literal reader computed the time in `i64` and panicked on overflow (a debug-build abort; release builds would have wrapped to a wrong date). JavaScript itself gives `NaN` for any time beyond ±8.64 × 10¹⁵ ms (its `TimeClip`, about ±275,000 years). The reader now rejects arguments and carried years past that range, sums in `i128`, and gives `null` (a gap) for an out-of-range time, as a chart drawn by JavaScript would show nothing there. The crash input is committed as the fuzz seed `seed-regression-date-utc-overflow.html` and replayed by a unit test.
- **Evidence:** `chartjson::literal::tests::dates_outside_javascripts_range_are_gaps_not_overflows`, `chartjson::tests::fuzz_regressions_read_without_panicking`; the fix PR
- **Evidence level / confidence:** EV-C / Strong for this path; other arithmetic on parsed numbers in the extractors is bounded by the point and work budgets, and the nightly fuzz targets keep running on it
- **Affects:** C01-T06, NFR-05 (untrusted input), 12 §6
- **Papers:** none yet

### F-169 · Fuzzing found two decoders that trusted what the input declared: SVG arc sizes and Parquet page-header wire types

- **Date:** 2026-10-27, extended 2026-10-29 · **Phase:** C01 · **Type:** engineering (security) · **Status:** new
- **Statement:** Two cases, each fixed by checking the input before a third-party decoder sees it:
  - **SVG arcs.** The `svg_chart` fuzz target found Plotly pie slices whose arcs were enormous: once a radius of about 2.4 × 10⁴⁸ (2.4 GB allocated, over libFuzzer's 2,048 MB limit), and once a normal radius with an end point about 10³⁵ away, which SVG enlarges the radius to reach (over the 10 s timeout). `svgtypes`' simplifying path parser converts an arc to cubic Béziers eagerly, and the segment count grows with the arc's size. PLOTSONA now scans each path first, tracking the current point through relative commands, and refuses an arc whose radius or either end lies beyond 10⁹ units, or is not a number (`SNR-ENG-307`).
  - **Parquet page headers.** The `columnar_read` target found a 2 KB file that kept parquet busy for about 1.7 s in a release build (over the timeout with sanitizers). One data page header sent field 6 (`index_page_header`, a struct) with a boolean wire type. The data layer's Thrift walk (#146, F-071) skipped it as a one-byte boolean, but parquet reads a known field by its ID whatever the wire type, so it parsed the following bytes as a struct and ran into a huge collection. The walk now checks the declared wire type of every field parquet.thrift gives a page header and the structs inside it (data page v1 and v2, dictionary page, statistics), and refuses a mismatch as malformed, in 0.2 ms.
  - Each input is a committed `seed-regression-*` fuzz seed, replayed by a test (`chartjson::tests::fuzz_regressions_read_without_panicking` in PLOTSONA, `fuzz_regressions` in `sonarithm-data`).
- **Evidence:** the tests above; `source::thrift::tests::page_header_fields_must_carry_their_declared_wire_types`; nightly run 40845510574; the fix PR
- **Evidence level / confidence:** EV-C / Strong for these paths. The Parquet footer is walked without a schema, so a wire-type mismatch there would still reach parquet; no fuzz input has shown one yet, TODO(verify) with a schema for `FileMetaData`. Other `svgtypes` conversions (smooth curves, quadratics) emit one segment each and are bounded by the work budget
- **Affects:** C01-T07, A04 (Parquet source), NFR-05 (untrusted input), 12 §6; possible upstream reports to `svgtypes` (a lazy or bounded arc conversion) and `parquet` (type-checked field reads)
- **Papers:** none yet

### F-170 · Tauri 2.12 cannot turn off WebView2's browser accelerator keys, although wry can

- **Date:** 2026-10-29 · **Phase:** B01 · **Type:** engineering (accessibility) · **Status:** new
- **Statement:** WebView2 enables browser accelerator keys by default: F5 and Ctrl+R reload, Ctrl+F finds, F7 offers caret browsing, Alt+Left goes back, and F12 opens developer tools when they are enabled. Each of these would take the UI away from a keyboard or screen-reader user (keyboard §12.3). wry 0.57 has `with_browser_accelerator_keys(false)`, but Tauri 2.12.4's `WebviewWindowBuilder` and its runtime do not pass the option through, so the host sets `ICoreWebView2Settings3::AreBrowserAcceleratorKeysEnabled` itself through `with_webview` and reads it back. That needs `unsafe` COM calls ([ADR-0025](../decisions/0025-unsafe-register-desktop-host.md)). Tauri's `zoom_hotkeys_enabled` is already off by default. A page-level guard that calls `preventDefault` covers WKWebView and WebKitGTK too, but on its own it cannot be trusted for keys WebView2 handles before the page sees them.
- **Evidence:** source read of `tauri` 2.12.4, `tauri-runtime-wry` 2.12.2 and `wry` 0.57.0 (no `browser_accelerator_keys` outside wry); the `desktop` CI job's smoke report (`browserAccelerators`)
- **Evidence level / confidence:** EV-C / Strong for the API gap; which keys a page can block in WebView2 is not measured, TODO(verify) during the NVDA walkthrough
- **Affects:** B01-T03, KB-04, A11Y-05, keyboard §12.3, ADR-0025
- **Papers:** none yet

### F-166 · MAIDR's data schema states no version and leaves stacked bars undocumented

- **Date:** 2026-10-26 · **Phase:** C01 · **Type:** engineering · **Status:** new
- **Statement:** MAIDR's published data schema (`docs/SCHEMA.md` in `xability/maidr`, main branch, read 2026-10-26) gives the shape of `data` for bar, line, step, point, box, heat, hist, dodged_bar, pie, smooth and candlestick layers but states no schema version; the package was the TypeScript rewrite (4.x), and the README's example writes axis labels as strings (`axes: { x: 'Quarter' }`) where the schema writes objects (`{ x: { label } }`). The `stacked_bar` and `stacked_normalized_bar` layers are listed as stable without a data example; their selector grid suggests the `dodged_bar` shape (one list per series), which the C01-T10 importer assumes. A MAIDR document therefore cannot say which schema it follows, so an importer must accept both label forms and flag the version it was written against.
- **Evidence:** `sonarithm_plotsona::import::maidr` module docs; `crates/engines/sonarithm-plotsona/tests/import/maidr/`; the C01-T10 PR
- **Evidence level / confidence:** EV-C / Moderate: one reading of the documentation; no MAIDR-produced file was checked, TODO(verify) against files MAIDR's Python binding writes
- **Affects:** C01-T10, FR-027, 04 §9
- **Papers:** none yet

### F-167 · All 67 corpus charts extract with the right class, within 0.15 % and an RMS-F1 of at least 0.998

- **Date:** 2026-10-26 · **Phase:** C01 · **Type:** benchmark · **Status:** new
- **Statement:** The C01-T11 harness scores DS-007, 67 charts and 1,778 values: 22 Office (XLSX, PPTX, DOCX), 24 chart-JSON (Vega-Lite, Vega, Plotly, Highcharts, three in HTML pages), 12 SVG and 9 vector PDF. Every chart has the right provenance class (`exact` for Office and chart JSON, `vector` for SVG and PDF). The exact tiers have zero error and an RMS-F1 of 1. The vector tiers' worst error is 0.147 % of the chart's largest value (Vega-Lite area, in SVG and in PDF), the lowest RMS-F1 0.9986 and the worst resampled curve error 0.206 %. All are inside the C01 bar of 0.5 % (notes/06 §8). The vector error is the half-pixel tick offset of F-163; the curve error is larger because interpolation between points carries it over the whole span.
- **Evidence:** `crates/engines/sonarithm-plotsona/src/accuracy.rs` and its snapshot (the per-chart table); the CI job `chart-accuracy` uploads the same report; the C01-T11 PR
- **Evidence level / confidence:** EV-C / Strong for this corpus. The corpus is generated by the project from four synthetic datasets, so it measures the extractors on well-formed files from seven writers; charts from other writers, real-world files and hand-edited charts are not measured. RMS-F1 uses exact key matching (stricter than `DePlot`'s edit distance), TODO(verify) against its reference implementation before comparing numbers across papers
- **Affects:** C01 exit, FR-006, DS-007, F-163, 10 §3; the raster tier's baseline (C02)
- **Papers:** none yet

### F-171 · ECMA-402 has no unit for hertz or decibels, so React Aria's unit formatting cannot carry SONARITHM's units

- **Date:** 2026-10-30 · **Phase:** B02 · **Type:** engineering (accessibility) · **Status:** new
- **Statement:** `Intl.NumberFormat` with `{ style: "unit", unit: "hertz" }` throws `RangeError: Invalid unit argument` in Chromium (Playwright 1.64). ECMA-402's sanctioned unit list has seconds, percent, degrees Celsius and lengths, but not hertz, decibels, cents or semitones, which are SONARITHM's most common units. React Aria Components formats a slider's and a number field's value, including `aria-valuetext`, only through `formatOptions`. So its `Slider` and `NumberField` cannot say "440 Hz" or "−12.0 dB", and DL-P12 (one shared formatter for display and speech) cannot hold with them. B02-T05 builds the Slider from React Aria's hooks (`useSliderState` with a formatter backed by the `unit-*` Fluent messages). The NumberField stays on React Aria Components for Intl units for now, and React Aria spells seconds "secs" where `Intl` writes "sec" (#389).
- **Evidence:** `packages/ui/src/components/Slider.stories.tsx` (`aria-valuetext` "440 Hz" from `unit-hertz`); the failing run before the change (RangeError); ECMA-402 sanctioned units (TODO(verify): cite the edition's table)
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** B02-T05, DL-P12, A11Y-12, #389
- **Papers:** none yet

### F-172 · React Aria's Tree is always a tree grid, and its Button drops `aria-hidden`

- **Date:** 2026-10-30 · **Phase:** B02 · **Type:** accessibility · **Status:** new
- **Statement:** React Aria Components 1.22's `useTree` sets `role="treegrid"` with no option for `role="tree"`, which is why NVDA reads the dataset tree as a table (#383, F-045). The doubled row name came from the expand button, labelled "Expand" plus the row's ID, inside the row's only cell. That button is outside the Tab order (`excludeFromTabOrder`), and keys expand the row itself. React Aria's `Button` passes only known DOM props, so `aria-hidden` set on it is dropped; a wrapping `<span aria-hidden="true">` does hide it. axe accepts this because the hidden button is not tabbable. After the change, each row's cell is named by its title alone (story test).
- **Evidence:** `packages/ui/src/components/Tree.stories.tsx` (cell names, no exposed button); `react-aria` 3.53.1 `useTree`; issue #383
- **Evidence level / confidence:** EV-C / Strong for the DOM; whether NVDA and Narrator accept the tree grid as a tree is for the B02-T10 walkthrough
- **Affects:** B02-T05, #383, ADR-0003, A11Y-18
- **Papers:** none yet

### F-173 · Under colour-vision deficiency the signal colours collapse, but the indicators keep 3:1

- **Date:** 2026-10-30 · **Phase:** B02 · **Type:** accessibility · **Status:** new
- **Statement:** The B02 design review simulated protanopia, deuteranopia and tritanopia (Machado, Oliveira and Fernandes 2009, severity 1.0, on linear sRGB) and achromatopsia (relative luminance) on the rendered tokens of all four themes. `focus`, `accent` and `border-strong` keep at least 3:1 against `surface-0..3` for every deficiency; the lowest is 3.03:1, dark `border-strong` on `surface-3`, the same as without simulation. The signal colours do not stay apart: the closest pair falls to an OKLab distance of 0.006 (dark, achromatopsia, warning and success), 0.018 (high contrast light, achromatopsia, error and success) and 0.039 (light, deuteranopia, error and success), against about 0.02 for a just-noticeable difference. No token change can fix this for three saturated hues of similar lightness, so the existing rule holds: a signal colour never carries meaning without text or an icon (DL-X08, §5.3). Every status view in later phases must pass that check in the review record.
- **Evidence:** `packages/ui/tokens/cvd.ts`; `packages/ui/test/cvd.test.ts` (`a11y_25 indicators keep 3 to 1 under every cvd type`, `dl_x08 some signal pairs collapse under cvd so signals need text`); [B02 design review](../sdlc/reviews/B02-design-review.md) (the per-theme table)
- **Evidence level / confidence:** EV-C / Moderate. A simulation, not a test with CVD viewers; the severity-1.0 matrices model full dichromacy, so anomalous trichromats see more difference than shown. Matrix values TODO(verify) against the paper's published table
- **Affects:** B02-T09, DL-X08, A11Y-25, design-language §5.3; B04 series colours (§6)
- **Papers:** none yet

### F-180 · Raster line charts read through hand-entered anchors within 0.15 % median error at 1x and 2x

- **Date:** 2026-10-30 · **Phase:** C02 · **Type:** benchmark · **Status:** new
- **Statement:** The raster line extractor (C02-T03) reads the line charts of DS-007's raster part: Vega-Lite, Plotly and D3 renders at 1x and 2x (vl-convert 1.9.0, resvg, anti-aliased), three series each, 18 series in all. The calibration is entered the way a person would click it: the outermost value ticks and every category label, taken from the SVG's axes and scaled to the image. The median error per series is 0.05 % to 0.15 % of the chart's largest value, and 2x is no worse than 1x. The C02 bar is 2 % (notes/06 §8). Of the 216 values, one category point was not found (plotly-line at 2x). The error is close to F-163's vector error, so on clean renders the anchors' half-pixel placement, not the line search, sets the limit.
- **Evidence:** `crates/engines/sonarithm-plotsona/src/raster/extract/tests.rs` (`raster_line_charts_read_within_two_percent`, which prints each series' median); the C02-T03 PR (#395)
- **Evidence level / confidence:** EV-C / Moderate. These are clean, anti-aliased renders of synthetic data with exact anchors; JPEG artefacts, scans, thick or dashed lines, crossing series of one colour and anchors clicked by people are not measured. C02-T08 adds those and the CI job
- **Affects:** C02 exit, FR-007, FR-008, DS-007, F-163, 10 §3
- **Papers:** none yet

### F-181 · A palette colour can sit inside the default colour distance of a chart's grey axis line

- **Date:** 2026-10-30 · **Phase:** C02 · **Type:** engineering · **Status:** new
- **Statement:** Vega's first category colour, `#4c78a8` (76, 120, 168), lies 69.9 from its axis-domain grey `#888` (136, 136, 136) in Euclidean 8-bit RGB. With a fixed foreground threshold of 70, the axis line counted as the blue series, and X step followed the axis (median error 45 %). The other series were unaffected. SONARITHM now lowers each automatically found series colour's threshold to half its distance to the nearest grey and to the nearest other series colour (32.5 for that blue); the series then reads at 0.13 %. A fixed colour-distance threshold is not safe when colours are picked automatically. A threshold the user sets for a colour they picked is unchanged.
- **Evidence:** `raster::colour::separating_threshold`; the failing run before the change (vl-line@1x, series 3); Vega's default palette and axis colours (TODO(verify): cite the Vega config defaults page)
- **Evidence level / confidence:** EV-C / Strong for this case
- **Affects:** C02-T03, C02-T04 (bars use the same colours), 10 §3
- **Papers:** none yet

### F-182 · Raster bars and scatter markers read within 0.11 % with every marker counted

- **Date:** 2026-10-30 · **Phase:** C02 · **Type:** benchmark · **Status:** new
- **Statement:** On DS-007's raster part (vl-convert 1.9.0 renders at 1x and 2x, anchors entered on the outermost ticks and category labels), C02-T04 classifies every bar and scatter render correctly. The bar charts (Vega-Lite, Plotly, D3; five categories) read with a median error of 0 % to 0.11 % of the largest value, the worst bar 0.11 %. The scatter plots (60 points each) report exactly 60 markers in all six renders, with each truth point's nearest marker at a median of at most 0.07 % of the x span and 0.11 % of the y span. Before fragments were joined, Vega-Lite's hollow circles gave 62 markers: anti-aliasing broke one ring into three arcs. As with lines (F-180), the anchors' half-pixel placement, not the detector, sets the error on clean renders.
- **Evidence:** `crates/engines/sonarithm-plotsona/src/raster/extract/tests.rs` (`raster_bar_charts_read_within_two_percent`, `raster_scatter_charts_report_their_markers`, which print each render's figures); `raster/marks/tests.rs`; the C02-T04 PR
- **Evidence level / confidence:** EV-C / Moderate. Clean renders of synthetic data, well-separated markers and five bars; overlapping markers in dense scatters, stacked and grouped bars, horizontal bars, JPEG artefacts and anchors clicked by people are not measured (C02-T08)
- **Affects:** C02 exit, FR-007, FR-008, DS-007, F-180, 10 §3
- **Papers:** none yet

### F-174 · Okabe–Ito keeps 3:1 and stays apart under CVD only if light themes darken its warm hues to browns

- **Date:** 2026-10-30 · **Phase:** B04 · **Type:** accessibility · **Status:** new
- **Statement:** Taken as published, four Okabe–Ito colours fall below 3:1 on the light surfaces (orange, sky blue, yellow and reddish purple; §6), and black fails on dark. Darkening each colour only to 3:1 makes the light palette's lightness so uniform that, under deuteranopia, series 4 (yellow) and 6 (vermillion) come within ΔE_OK 0.011 of each other, about half a just-noticeable difference. The derivation in `packages/ui/tokens/series.ts` changes only OKLCH lightness, and darkens one member of the closest pair until every pair is at least 0.03 apart under protanopia, deuteranopia and tritanopia. The result:
  - Closest pairs: light 0.031, high contrast light 0.031, dark 0.075, high contrast dark 0.051.
  - The light theme's orange, yellow and vermillion become #6C4200, #443E00 and #762300: they lose the identity their names suggest.
  - 0.04 is not reachable on light: the loop pushes colours to black.
  - Achromatopsia is not reachable at all for eight hues at 3:1, so the dash pattern, marker and label of every series carry it (§6).
- **Evidence:** `packages/ui/test/series.test.ts` (`dl_x08 the series stay apart under every dichromacy`, `a11y_25 the series meet 3 to 1 …`, `the recipe's series are what the derivation gives`); `node packages/ui/tokens/series-print.ts`; the cvd.ts simulation of F-173
- **Evidence level / confidence:** EV-C / Moderate. A simulation, not a test with viewers; the 0.03 threshold (1.5 just-noticeable differences) is a proposal, flagged INFER in the code
- **Affects:** B04-T01, design-language §6, DL-X08, A11Y-25; legends and direct labels (B04), a lighter light-theme plot background if the browns are judged unacceptable
- **Papers:** none yet

### F-175 · The Windows network-deny harness blamed a test binary for the probe's attempts, through a reused process ID

- **Date:** 2026-10-30 · **Phase:** B01 · **Type:** engineering · **Status:** new
- **Statement:** On #406's CI, `network-deny (windows-latest)` reported that `speech-c7bd1538ecf07f1c.exe` made 2 connection attempts (#409). The harness's own trace shows otherwise. Both events name the application `network_probe-3f7721675b72fccf.exe`, both go to 192.0.2.1:9 (the probe's TEST-NET-1 target), and both carry PID 6916. That is the self-test probe's deliberate pair, made one step earlier as PID 6916. Windows then gave PID 6916 to the `speech` test binary, and the harness matches Security-log events by PID alone, over a window that starts 60 s before the run. The speech path made no connection: its tests use a recording speaker, not the OS voice. The harness now counts an event only when its application file name matches the executable as well.
- **Evidence:** job 124105949271 of run 41068449405 (the attempt lines with the probe's path); `xtask/src/network_deny.rs` `wfp_events_of_an_earlier_process_with_the_same_pid_do_not_count`
- **Evidence level / confidence:** EV-C / Strong for this run: the application path and the destination identify the probe. Whether the OS voice (SAPI or OneCore) would connect when self-voicing really speaks is not covered by any test, because no test drives the OS speaker; TODO(verify) with a real voice under the harness
- **Affects:** NFR-04, ADR-0012, #409; testing-strategy §10; macOS's sandbox log is also read by PID (sandbox_lines), with the same reuse risk
- **Papers:** none yet

### F-183 · Clean raster line and bar charts read within 0.14 % median error at every resolution, but JPEG artefacts break automatic series colours

- **Date:** 2026-10-30 · **Phase:** C02 · **Type:** benchmark · **Status:** new
- **Statement:** The C02-T08 harness scores the raster line and bar charts of DS-007 (Vega-Lite, Plotly and D3; three line charts of 36 values and three bar charts of 5) rendered by vl-convert 1.9.0 at 1x, 1.5x and 2x, and at 1x without anti-aliasing, 24 clean PNG renders in all, read through anchors placed on the SVG's ticks. Every clean render reads as `cv_estimate` with a confidence; the worst median error is 0.14 % of the chart's largest value (crisp D3 line) and the lowest RMS-F1 0.994, well inside the C02 bar of 2 %. The same renders re-encoded as JPEG fare differently: the bar charts keep their accuracy at quality 90 and 60 except D3's (whose thin bars lose most categories), but line charts often fail at quality 90 and mostly fail at 60 (no series, or one or two of three). Chroma subsampling and ringing spread each line colour over many nearby shades, so automatic series-colour detection (C02-T03) splits or drops series. Plotly's line charts have one point per series near 8.6 % off at every clean resolution, where the line meets a marker of the same colour; the median is unaffected.
- **Evidence:** `crates/engines/sonarithm-plotsona/src/accuracy/raster.rs` (`the_raster_corpus_meets_the_c02_accuracy_bar`, which writes the per-render table); the CI artefact `chart-accuracy` (`chart-accuracy-raster.md`); the C02-T08 PR
- **Evidence level / confidence:** EV-C / Strong for clean renders of this corpus; Moderate for JPEG (two qualities from one encoder, the `image` crate's). Scans, photographs, thick or dashed lines, overlapping series of one colour and anchors clicked by people are not measured
- **Affects:** C02 exit (FR-007, SDR-42), DS-007, F-180, F-182, F-181 (colour thresholds), 10 §3; a follow-up for JPEG robustness (colour clustering before series detection, or a user-picked colour per series as WebPlotDigitizer's documentation describes)
- **Papers:** none yet

### F-184 · Series of estimates were announced like exact data, and the lowest confidence is named relative to each series

- **Date:** 2026-10-30 · **Phase:** C02 · **Type:** engineering (accessibility) · **Status:** new
- **Statement:** Auditing announcements for C02-T09 found that AUDAXIS labelled each estimated *point* at both verbosities (03 §4 rule 3), but a *series* or *segment* made of estimates was announced with its count and range and no qualifier, so a listener moving by series heard estimated data as if it were exact. Series and segments now carry the estimate mix: terse "estimated" or "partly estimated"; verbose "N of M points estimated from a chart image, median confidence …". Where a series is least certain is named relative to the series, not against a fixed cut-off: the window of max(3, n/10) consecutive estimated points with the lowest median confidence, said only when that median is below the series' median ("lowest confidence around March, median 0.41"). The extraction confidence is uncalibrated (notes/06 §8, C02-T05), so an absolute threshold such as 0.5 would claim more than the number means; OD-07 records that P08/H-06 must decide one. The facade's text description names the same stretch by time. The keyboard guide's terse point example began with "About", which would have put estimate wording into the value part, outside the Provenance part a listener can move (A11Y-12); the example now ends in "Estimated." as the composer says.
- **Evidence:** `crates/engines/sonarithm-audaxis/tests/announce.rs` (`a11y_02_series_and_segments_of_estimates_say_so`); `sonarithm_core::lowest_confidence_stretch` and its tests; keyboard-and-navigation §8.2; the C02-T09 PR
- **Evidence level / confidence:** EV-C / Strong for the gap; the stretch rule is a design choice awaiting P08
- **Affects:** C02-T09, A11Y-02, A11Y-12, A11Y-24, FR-008, OD-07, H-06
- **Papers:** none yet

### F-203 · A glide's last breakpoint is a hold, not a row: F-193 misread it as an inclusive range end

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (correctness) · **Status:** new · **Supersedes:** F-193
- **Statement:** NUMISONA's glide `src` ranges are one past the end, as `RowRange` documents. A glide over n rows has n + 1 breakpoints because the last one holds the final value for one point spacing (#446): the cubic's 1007-row table ends with a glide over rows 978 to 1006, `src` 978..1007, with 30 breakpoints. F-193 took that extra breakpoint for an inclusive last row, and CURVASONA's cue timing gave it to the row after the glide: at a pole, the empty row between two glides. Under `duration` pacing the hold's time equals that row's slot, so nothing showed. On x-linear time (#441) it put `tan(x)`'s pole cue at −3π/2 2.1 ms late (0.232177 s, not 0.230089 s). The cue timing now maps one breakpoint per row of the one-past-the-end range and leaves out the hold. A row outside the timed rows, such as `ln(x)`'s pole at 0 just after its undefined span, now has its time extended along the line through the two nearest timed rows, instead of taking the first one's time; it lands on its x-linear time (2.2857 s, not 2.2903 s). The "undefined" cue at the start of a span that opens the domain (`ln`, `sqrt`, the semicircle, `atanh`, `x^(1/3)`) then sounds at 0 s, at its own x, instead of merging with the next cue. Other readers of glide `src` that F-193 worried about need no change.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/cues.rs` (`row_times`, `time_at`, `extend`); a probe of `tan(x)` over [−5, 5]: glides `src` 0..29, 30..345, 346..661, 662..977, 978..1007 with 30, 316, 316, 316 and 30 breakpoints on a 1007-row table; the test `f_200_cue_times_follow_x_exactly` over the 40-curve suite; the curvasona-suite records (5 curves gain their opening "undefined" cue)
- **Evidence level / confidence:** EV-D / Strong (measured, with a test over 40 curves)
- **Affects:** C03-T04 (cue timing), C03-T07, C03-T06; corrects F-193
- **Papers:** none yet

### F-202 · On x-linear time every function cue lands on its x exactly

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (timing) · **Status:** new
- **Statement:** With function specs on `substrate.time { field: "x", pace: { secondsPerUnit: T/(max − min) } }` (#441, after NUMISONA's #446 glide hold), each cue of the cubic `x^3 − 3x` over [−3, 3] at T = 8 s sounds within 1e-9 s of (x + 3)/6 · 8: the zeros at ∓√3 at 1.6906 and 6.3094 s, against 1.6909 and 6.3011 s with `duration` pacing (F-200). Across the 40-curve suite, every cue does too, except cues merged within RFC-0007's 150 ms window, which keep the earlier time. The rows inserted at critical points no longer move anything. A function spec now lasts T plus the glide's hold of one point spacing: 8.008 s for 1003 points, against 8.000 s before. Curves undefined at the right end of their domain end at their last defined point (6.1 to 6.8 s for the semicircle, `atanh`, `asin` and `acos`).
- **Evidence:** the test `f_200_cue_times_follow_x_exactly`; the `quick_function` CLI snapshot (cue span 1.691 to 6.309 s, duration 8.008 s); `cargo xtask replication`, where only the 40 curvasona-suite specs and records moved
- **Evidence level / confidence:** EV-D / Strong (measured, tested over 40 curves)
- **Affects:** C03-T07 (`Function::spec`, `quick --function`), C03-T06 (the 40-curve gallery), the 04 §6.3 example; addresses F-200
- **Papers:** none yet

### F-204 · CURVASONA sampled functions with each platform's own maths library, so one function gave three Scores

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (determinism) · **Status:** new
- **Statement:** The replication gallery's curvasona-suite records, rendered on HW-01 (Windows 11), matched CI's Windows job but failed `the_replication_gallery_renders_reproducibly` on CI Ubuntu and macOS (#449, job 124767740975, ebf14dd1 merged into 41b7a992). A local re-record after merging `main` changed none of the 129 files, so the failure was not a stale record. The cause: CURVASONA evaluates expressions through exmex, and exmex's default operators call the `std` float functions (`sin`, `exp`, `ln`, `powf`…), which each platform's maths library computes to slightly different last bits. Two step sizes in the derivatives also used `std` (`EPSILON.cbrt()`, `EPSILON.powf(0.25)`). The sampled `y` and `dy` columns therefore differed by platform, and so did the data fingerprint, the Score's hash and the render, against ADR-0013 §1 (a byte-identical Score from platform-independent maths). Which values differed on Linux and macOS was not inspected: CI reports only that the file differs. The fix gives exmex its own operator set (`expr/ops.rs`) in which every admitted function and `^` is `libm`'s, folds constant powers with `libm::pow`, and writes the two step sizes with `libm` or as the exact constant 2^-13.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/expr/ops.rs`; the test `adr_0013_every_function_evaluates_with_libm_bit_for_bit` (every name in `FUNCTIONS`, and `^`, bit for bit against `libm` at six points); CI's three platforms on #449 once it is re-recorded on top of the fix. Re-recorded on HW-01 (Windows 11), the fix moved 30 of the 40 suite tables and one render (the inverse hyperbolic tangent's audio; its loudness, peak and duration are unchanged); a bisect puts every other moved field on arrow 60.2 (#470, F-222)
- **Evidence level / confidence:** EV-D / Strong for the cause (the failing OS set, the zero-change local re-record, and exmex's operator source); cross-platform agreement after the fix is shown by #449's CI, not yet
- **Affects:** ADR-0013 §1; every function spec's Score and manifest (C03-T02, C03-T06, C03-T07); the curvasona-suite records; any snapshot that holds a function's full-precision values

### F-318 · One spike makes `changepoints` report false changes, and a bounded loss stops that without losing real ones

- **Date:** 2026-12-27 · **Phase:** C05 (affects C05-T03) · **Type:** engineering (detector design) · **Status:** open; the bounded loss was built and not taken (F-322)
- **Statement:** with one spike of 12 noise standard deviations in a series of 100 values without any change, today's detector reports a change in 95 % of 1,000 series (noise alone: 9 %). The bounded loss of Fearnhead and Rigaill, prototyped with segments of at least 5 values, reports one in 6 % (noise alone: 8 %).
- **Size of the spike:** at 100 values, spikes of 4, 6, 8 and 20 standard deviations give 12, 27, 53 and 100 % today, and 6 to 7 % with the bounded loss.
- **A real step of 6 with a spike of 12 within 4 values of it:** today one change at the right place in 0.4 to 94 % of the series, below 5 % in 14 of 18 positions; with the bounded loss in 94.8 to 96.2 % at every position.
- **Real shifts without a spike:** a shift of 4 or more standard deviations over at least 5 values is found nearly as often as today (91 to 96 %, today 94 to 96 %). A shift of 3 over 5 values falls from 91 to 77 %. Shifts of only 3 values, which today finds as two changes with wider segments (90 % at 6 standard deviations), are taken as outliers.
- **GEN-012 with 3 spikes:** precision 39 % today and 99 % with the bounded loss; recall 100 % for both.
- **Two simpler repairs fail:** replacing values far from their segment's median finds a step with a spike 3 values before it in 4 to 84 % of the series, and replacing values far from both neighbours' medians one with a spike 2 values before it in 35 to 88 %.
- **Time:** today a level series of 100,000 values takes 93 s, because PELT prunes nothing without changes; the prototype takes 0.2 s. 10,000 values: 0.8 to 1.0 s and 0.01 s.
- **Also seen:** in 15 of 500 series with five spikes, PELT with its pruning finds another result than without. The pruning rule does not hold with a shortest segment of 5, so "exactly" in the module's text is not right.
- **Evidence:** Fearnhead & Rigaill (2019), *JASA* 114(525):169–183, [doi:10.1080/01621459.2017.1385466](https://doi.org/10.1080/01621459.2017.1385466), read in the [arXiv version](https://arxiv.org/abs/1609.07363): threshold 3 standard deviations. Measured on HW-01 in a release build with Gaussian noise, 500 or 1,000 seeds a row (120 at 1,000 values). The prototype is not in the repository and copies no code of the authors.
- **Evidence level / confidence:** EV-C / Strong for the comparison on made series; nothing was measured on real data
- **Affects:** `detect/changepoints.rs`, ADR-0031, F-264
- **Papers:** none

### F-317 · Counting nodes instead of evaluations keeps the slowest function near 2 seconds and costs ordinary ones nothing

- **Date:** 2026-12-27 · **Phase:** C03 (affects C03-T02, C03-T03) · **Type:** benchmark · **Status:** new
- **Statement:** with work counted in nodes, the slowest of 29 constructed expressions took 1.7 to 1.9 s to sample and search at 100,000 samples, on seven domains (before: 24.9 s at 10,000 samples). A comparison set of 6,232 cases, up to 100,000 samples, gives the same rows, values and critical points as before to the last bit, except for the 7 whose list was already cut at 1,000: they now say so, and the table of `sin(100*x)` has one row less, because its list now ends before a place that it could not list completely.
- **Cost model:** an evaluation takes about 45 ns and 4 ns for each node; a power 10 to 45 ns, a sine 3 to 10 ns, but 50 to 100 ns when its argument is very large; a product with a subnormal number about 50 ns more. How often the slow cases occur must be counted at places that are not special, and at the samples too: `x - floor(x)` is 0 at the quarters of [0, 4] and at every whole number, and expressions 4 times as expensive as counted passed.
- **What it costs:** an expression that is long and sampled very densely can now be refused, with the number of samples that are possible, such as 100 terms of `x^x` at 100,000 samples (70,972).
- **Found by review:** three versions, whose tests all passed, broke their own rules, among others in these ways: short functions lost their last extremum at 100,000 samples, because their second derivative has more than 1,300 nodes; undefined samples were joined to a span over places where the function is defined; a compile could list less than the function had shown, because it searched the table's rows and not the grid; and a cheaper, numerical second derivative gave inflections at wrong places near x = 100,000 (worked out by the reviewer from the code, not run).
- **Evidence:** release builds on HW-01, one run each while other programs ran, so the times vary (one case 0.9 to 1.8 s). The counts do not: the same function stops at the same x on every run. Tests: those named `f_316_…`.
- **Limits:** the budgets are a choice (`INFER`). A function so long that its first derivative is too costly for its samples (about 2,900 nodes at 100,000 samples, such as a product of 20 sines) gets numerical derivatives, whose extrema and inflections are approximate far from 0; before, they came from the expression. A slower computer waits longer, the wait still holds the app's lock, and opening a project with such a function can search it up to three times.
- **Evidence level / confidence:** EV-C / Strong for the unchanged results, Moderate for the times
- **Affects:** 07 CURVASONA, ADR-0028, ADR-0013
- **Papers:** none

### F-316 · The search for a function's features can take minutes, stop short without saying so, and call a defined function undefined

- **Date:** 2026-12-27 · **Phase:** C03 (affects C03-T02, C03-T03) · **Type:** engineering (limits) · **Status:** resolved in #547 (2026-12-27): sampling, scan and search have a budget of counted work each, and a list that is cut says up to where; numbers in F-317
- **Statement:** the limit of 1,000,000 evaluations covers the sampling and the scan for poles, but not the search for zeros, extrema and inflections. (1) A constructed expression of about 460 characters took 2.7 s at the default 1,000 samples, 7.7 s at 3,000 and 24.9 s at 10,000; the time grows with the samples, so 100,000, the most the dialog allows, would take about 4 minutes (not run). `function_open` holds the app's only lock and cannot be cancelled, so Stop all audio waits; a project file can hold such a function. (2) The list of features is cut to its 1,000 leftmost without notice: for `sin(100*x)` on [−10, 10] at the default samples it ends at x = 0.47. (3) When the scan runs out of evaluations, its missing values count as undefined: the sum of 1/(x+11) to 1/(x+19), defined on all of [−10, 10], is reported undefined everywhere at 100,000 samples, with a note that only says that some features may be missing.
- **Evidence:** `sample_function` in a release build on HW-01, one run each. Ordinary functions are not slow: `x^2` and `sin(x)/x` took 0.05 and 0.08 s at 100,000 samples. That (1) blocks the app was read in the code, not tried in it.
- **Evidence level / confidence:** EV-C / Strong for (2) and (3), Moderate for (1)
- **Affects:** 07 CURVASONA, 12 §6, A11Y-15, ADR-0028
- **Papers:** none

### F-315 · A fuzz target failed for eight weeks, mostly on the sanitizer's memory and not the parser's

- **Date:** 2026-12-27 · **Phase:** C03 (affects testing-strategy §7) · **Type:** engineering (testing) · **Status:** fixed in #547 (2026-12-27), open until a night on Linux has passed
- **Statement:** the nightly fuzzing of `expr_parse` failed on all 56 scheduled runs from 2026-10-31 to 2026-12-26: 43 ended at the 2 GB memory limit, 12 with one panic (a written-out form longer than 1,024 characters, fixed in #528) and 1 with a stack overflow (F-192). The memory was not the parser's: 34 MB were in use at the limit on 2026-12-26. AddressSanitizer keeps the call stack of every distinct allocation, and a recursive parser makes new ones for ever; it also holds up to 256 MB of freed blocks.
- **Fix:** 8 frames for each allocation and 16 MB of freed blocks, for this target, in the nightly and the pull-request job. The latter had been close to failing: after its two minutes, the nights had used up to 1,968 MB. The limit stays at 2 GB, and the target now fails when one input takes more than 32 MB.
- **Evidence:** on HW-01, after about 60,000 inputs from the same start: 949 MB and rising with the defaults, 568 MB and rising with 16 MB of freed blocks alone, 116 MB and level with both changes as they are set now. 46 inputs from the nights, 20,000 made ones and the widest and deepest found took at most 11.4 MB and 10 ms each (release build) and kept nothing. Test: `f_315_an_expression_takes_little_memory_and_keeps_none`.
- **Limits:** measured on Windows for two minutes. Linux collects call stacks in another way, through frame pointers; if memory still climbs there, build the target with `-Cforce-frame-pointers=yes`.
- **Evidence level / confidence:** EV-C / Strong for the parser, Moderate for a whole night on Linux
- **Affects:** testing-strategy §7, ADR-0028
- **Papers:** none

### F-314 · After an output was opened again, the reported position could stand still for many seconds and then jump

- **Date:** 2026-12-27 · **Phase:** C05 (affects A07, B06) · **Type:** engineering (transport) · **Status:** resolved in #547 (2026-12-27)
- **Statement:** after a seek the transport ignores the engine's position until the engine has played a number of blocks. The engine counts from 0 when an output opens, but the number stayed, so the position of the next sound, or of the same one after a lost device, stood still until as much had been played as before the last seek. The sound itself was right; the playhead, the position that is said and the end of the sound were late. It is as old as the app core (2026-10-21), and listening live makes it more likely, because it seeks at times.
- **Evidence:** B05's real-app run measured 1.306 seconds of position for each second in the first file after a listening. This explains such a number; that it was the cause there is not shown. The fault itself was then seen in the real app (B05, b0993adc, Windows): in a file played after more than a minute of live listening, the meter showed sound from 0.8 s on, and the position stayed 0 for all of the 10 s that were watched. With the fix (9ceab3cb) it moved from the first second, at 0.999 of real time. Test: `the_position_moves_at_once_on_a_newly_opened_output`, which fails without either half of the fix.
- **Evidence level / confidence:** EV-C / Strong for the fault, Weak for the link to that measurement
- **Affects:** 06 §9, FR-050
- **Papers:** none

### F-312 · One spike stretched the suggested range of a live stream until everything else was a few notes

- **Date:** 2026-12-26 · **Phase:** C05 (affects B06-T06) · **Type:** engineering (live setup) · **Status:** resolved in #547 (2026-12-27)
- **Statement:** the setup suggested the lowest to the highest value that had come. For a sensor that moves between 29 and 71 and once sent 400 that was 0 to 400, so what it does all the time used a tenth of the pitch range.
- **Fix:** values far from the others are left out when they are lone, and the setup says so with the true lowest and highest (INFER). States that are mostly equal and two levels keep their whole range.
- **Evidence:** the tests `a_lone_extreme_does_not_stretch_the_suggested_range` and `states_and_levels_keep_their_whole_range`; constructed data.
- **Evidence level / confidence:** EV-C / Moderate for the fault, Weak for the limits (3 interquartile ranges, 5%)
- **Affects:** B06-T06, sound-design §10
- **Papers:** none

### F-311 · Live values outside the suggested range all sound as one note, and nothing said so

- **Date:** 2026-12-26 · **Phase:** C05 (affects B06-T06, B06-T07) · **Type:** perceptual (first listening by one person) and engineering · **Status:** resolved in #547 (2026-12-27); the range itself is still fixed for a listening
- **Statement:** the setup can start after 2 seconds of data, and its range stays. In a run with a sensor between about 29 and 71 it was 40 to 80, so for a third of each cycle one note was repeated. The first listener described "someone clicking a piano key"; how much of that was the range is not known. In that listener's second minute the range was 20 to 80 and only two spikes were outside, and they still could not easily follow the rise and fall, so the range alone was not the problem (one listener, weak evidence). On 2026-12-27 the same person heard the same constructed sensor as one continuous sound for a minute (611fdaa6, range 20 to 80, two spikes), and could follow the rise and fall clearly. So single notes at 5 rows a second may be the harder form for a slow movement. It is no test of that: one person, always in this order, who knew by then what to listen for and was asked about the rise and fall. No default was changed. In a simulation (1,000 runs, 5 rows a second), after 2 seconds a tenth or more of the next minute was outside in 59% of the runs for noise and in all of them for a sine of 10 seconds.
- **Fix:** many values outside are said once for each end while the sound plays, with the command for a new setup when that would help. The suggestion has room while the rows are young; this helps with noise (12%) and hardly with slow movement (98% for the sine).
- **Evidence:** the coordinator's measurement on 9573900a; the simulation; the tests `listen_live_a_range_that_is_too_small_is_said_once_and_a_new_setup_mends_it`, `many_values_outside_the_range_are_reported_once_for_each_end` and `a_young_range_has_room_that_does_not_cross_zero`.
- **Evidence level / confidence:** EV-C / Weak: one listener in two sessions, one constructed sensor and a simulation
- **Affects:** B06-T06, B06-T07, SDR-35, SDR-38, keyboard §9.2; a comparison for HP-21
- **Papers:** none

### F-313 · Live sound skipped about two seconds of data for good after any delay of more than two seconds

- **Date:** 2026-12-26 · **Phase:** C05 (affects B06-T07) · **Type:** engineering (live playback) · **Status:** resolved (#546)
- **Statement:** when the playhead was more than 4 s behind the newest data it jumped to 2 s behind, and the rows between were never heard, without a word. One stop of 2.3 s of the output or of the app's control thread, or of 3 s of the compiling thread, was enough, and so was an output clock 1.2 times too slow. A sensor that sends its rows in bursts more than about 4 s apart lost some of each burst, on an idle machine too: of 30 rows every 6 s, 21 to 25 were never heard. The first row after a gap was lost too when the last sound rang on past its time. A window that the engine refused because two swaps were waiting was dropped, so a slow sensor's row could be lost. In the other direction, a playhead nearly at the end jumped back and played up to 1.5 s twice.
- **Fix:** the playhead passes over silence only, and otherwise plays 1.5 times as fast until it has caught up, or at half speed when it is nearly at the end (INFER). A refused window is tried again.
- **Evidence:** two tests that failed on a macOS runner whose silent output has no real-time priority. On Windows the same two failures came from stalls put in on purpose: a 4 s stop of the control thread, or an output clock 4 times too slow, lost rows in both tests. Tests: `listen_live_a_burst_of_rows_is_heard_row_by_row`, `listen_live_a_stall_of_the_control_thread_loses_nothing`, `listen_live_a_stall_of_the_output_loses_nothing`. They read what the engine passed, not what a test happened to see.
- **In the real app** (B05, 2026-12-27, Windows debug builds on a real output at −60 dB, growing test files, single notes): before the fix (83940ca2), about 200 of 309 rows in bursts of 30 every 6 s were never passed. With it (b0993adc, and again on 9ceab3cb) every row was: 279 and 279 in such bursts, 268 and 269 with 12 s without rows and then 60 at once, 193 and 193 of an ordinary stream, 267 and 268 with the app's process stopped for some seconds. No underrun was reported.
- **Limits:** these are positions of the engine and readings of the meter; nobody listened. Workspace tests ran beside the runs on b0993adc. With a continuous sound the position also passed every row (280 of 280), but the sound was silent for about 0.6 s after each catch-up, which was another fault (F-287). A row is still lost when it leaves the window (30 s by default) before its turn: after a delay as long as the window, or, for a sensor with one row a minute, as long as the time between two rows. That is said since #547 (2026-12-27).
- **Evidence level / confidence:** EV-C / Strong for the cause, Moderate for the speeds, which nobody has heard
- **Affects:** B06-T07, FR-005, PB-11, SDR-19
- **Papers:** none

### F-310 · A newly opened output was louder than the volume for up to 10 ms

- **Date:** 2026-12-26 · **Phase:** B05 (affects A05, B01-T08) · **Type:** engineering (audio engine, hearing safety) · **Status:** resolved (#546)
- **Statement:** a new render graph started its master at 0 dB, and the volume was sent only after the device had opened. So the level glided down from 0 dB over the 10 ms of smoothing. In the real app at −60 dB, the first part of a live sound peaked at 0.011 and later parts at 0.0002, about 34 dB less; a file's first meter frame was about 7 dB above later ones. The start-up ramp of −20 dB kept it from being louder still. A stream rebuilt after a device loss, and sonification turned off, had the same gap by reading of the code.
- **Fix:** the volume, the ducker and the bus levels are in the graph before the stream opens or is rebuilt. A change while it plays still glides.
- **Evidence:** measured by B05 on Windows, debug build of next-batch 83940ca2, from the app's meter, one run each; nobody listened. Tests: `a11y_15_a_new_stream_starts_at_its_levels`, `a11y_15_a_rebuilt_stream_starts_at_its_levels`, `a11y_15_an_opened_output_starts_at_the_volume`, `a11y_15_a_new_graph_starts_at_its_volume_and_glides_after`.
- **Evidence level / confidence:** EV-C / Moderate: one machine, meter readings
- **Affects:** A11Y-15, A11Y-20, 06 §10
- **Papers:** none

### F-269 · A live stream that ran dry was never heard again, and a slow sensor was silent after its first row

- **Date:** 2026-12-26 · **Phase:** C05 (affects A05, B06-T07) · **Type:** engineering (audio engine, live playback) · **Status:** resolved (#546)
- **Statement:** two faults in how the audio engine takes a new plan. (1) At the end of a plan it stops, and the next window was taken over stopped. So a stream that paused for longer than the 2 s the sound is behind stayed silent for good, while the transport said `playing`. (2) A seek past the end of the current plan was cut off at that end before the longer plan came in, so a sensor with one row a minute was always one row behind. Of five rows only the first was heard, with the spec the setup writes too.
- **Fix:** a plan that ran out goes on in the next one unless it was paused or stopped, and a seek past the end is kept for the next plan.
- **Correction of F-268:** its 113 stops at 12 tracks and 174 at 16 came mostly from (1). On the fixed engine the same runs, with a window of 10,000 s, gave none at 1, 8 and 12 tracks and 4 at 16, the longest 2.1 s. Median compiles were 115, 850, 1,287 and 1,736 ms.
- **Evidence:** `a_plan_that_ran_out_goes_on_in_the_next_one`, `a_seek_past_the_end_goes_there_in_the_next_plan`, `listen_live_is_heard_again_after_a_gap` and the two `listen_live_a_slow_sensor_…` tests, all of which failed first; the stream soak with `--window 10000 --filled --mark tone --tracks N --detect`, one run of 60 s each on HW-01 with the null device.
- **Evidence level / confidence:** EV-C / Moderate: constructed streams, silent device
- **Affects:** FR-005, PB-11, 06 §4
- **Papers:** none

### F-268 · A live spec without a window keeps up with 8 tracks and breaks up with 12, and stops compiling after six hours of data

- **Date:** 2026-12-26 · **Phase:** C05 (affects B06-T07) · **Type:** engineering (live playback) · **Status:** resolved (#546): a default window of 30 s of sound, and a refusal of windows that no Score can hold. The counts of stops for 12 and 16 tracks are corrected in F-269
- **Statement:** without `data.source.window` each live window holds every row kept, up to 100,000. With tones and the outlier detector the median compile took 106 ms for 1 track, 460 ms for 4, 866 ms for 8, 1,356 ms for 12 and 2,067 ms for 16. The playhead never stopped or jumped up to 8 tracks; in 60 s it did so 113 times at 12 tracks and 174 times at 16. With a window of 30 s, 16 tracks took 5.1 ms and it never did. Separately, a window of more than 6 hours of sound does not compile (`SNR-COMP-021`), so a sensor that sends one row a second would stop being heard after 6 hours.
- **Evidence:** `cargo run -p sonarithm-app --example stream_soak --release -- --seconds 60 --rate 10 --window none --filled --mark tone --tracks N --detect` on HW-01, null device, no other compiler running. The 6-hour limit was seen in the compile of 100,000 rows at one a second, not by playing for 6 hours.
- **Evidence level / confidence:** EV-C / Moderate: one machine, one run for each case
- **Affects:** B06-T07, FR-005, PB-11
- **Papers:** none

### F-267 · The first fix of F-266 lost the last second or two before a sensor's restart

- **Date:** 2026-12-26 · **Phase:** C05 (affects B06-T07) · **Type:** engineering (live playback) · **Status:** resolved (#546)
- **Statement:** with F-266's fix, a window after the restart held only the new rows. Playback runs about 2 s behind the newest data, so what was still to be heard of the old rows was gone: 7 rows of a sensor with 5 rows a second. Old rows that came in the same second as the restart could be in no window at all.
- **Fix:** when the clock starts again, the old rows are compiled once more, and that window stays before the new ones until the playhead has passed it.
- **Evidence:** the tests `t_14_a_sensor_that_restarts_is_heard_row_by_row` (20 s) and `t_14_a_sensor_is_followed_for_a_minute`, which compare the rows the playhead passes with the rows written. The test of F-266 looked only at what was compiled, so it passed.
- **Evidence level / confidence:** EV-C / Moderate: constructed streams, no real sensor
- **Affects:** B06-T07, FR-005
- **Papers:** none

### F-266 · After a sensor restarts, a live stream's new data would have been silent until its clock caught up

- **Date:** 2026-12-26 · **Phase:** C05 (affects B06-T07) · **Type:** engineering (live playback) · **Status:** resolved (#546)
- **Statement:** a live window is sorted by the stream's time field. When a sensor restarts and counts from 0 again, its new rows sorted before the old ones, far behind the playhead, so they were unheard until the new clock had passed the old one's last value.
- **Fix:** a time more than 5 seconds before the latest one starts a new clock. The rows since then follow the ones before on the timeline. The 5 seconds are a proposal (INFER).
- **Evidence:** the test `listen_live_x_a_time_that_starts_again_plays_on`. Its first version passed on the old code, because the timeline did grow; it now checks that the newest row is at the end.
- **Evidence level / confidence:** EV-C / Moderate: one constructed stream, no real sensor
- **Affects:** B06-T07, FR-005
- **Papers:** none

### F-265 · A configured alarm on a glide or an audification makes no sound and no text

- **Date:** 2026-12-26 · **Phase:** C05 (affects B06-T04) · **Type:** accessibility (monitoring) · **Status:** resolved on 2026-12-26 (#545), confirmed by a run first: the alarm of a glide was only a landmark. An alarm whose detector was not in `analysis.detect` was silent too, and now warns (`SNR-SPEC-048`). An alarm on an audification whose filter leaves gaps stayed silent until C05-T13 (2026-12-28)
- **Statement:** SONOTRACE gives an event an earcon only when a note plays the event's first row. A person who sets an alarm on a series played as a glide or an audification gets no `E-ALARM`, and nothing says so.
- **Consequence:** the alarm cannot be trusted. The spoken alarms (keyboard §9.1) come from the same events, so it is not said either. With `analysis.detect`, the insight's calm `E-LANDMARK` still plays (RFC-0009 §3).
- **Why the tests pass:** the soundscape's tests and golden case use notes.
- **Evidence:** `crates/engines/sonarithm-sonotrace/src/monitor.rs` (`events`)
- **Evidence level / confidence:** EV-C / Moderate (read, not run)
- **Affects:** B06-T04, SDR-35, A11Y-08
- **Papers:** none

### F-264 · One outlier gives two change points

- **Date:** 2026-12-26 · **Phase:** C05 (affects C05-T03) · **Type:** engineering (detector design) · **Status:** open; two repairs were built and not taken (F-322)
- **Statement:** on a rising 20-row series with one spike at row 12 (95, among values near 46), `changepoints` reports a change at row 8 and one at row 13. The level never shifts.
- **Cause (read, not tested):** a segment has at least 5 rows (`MIN_SEGMENT`), so the spike and the four rows before it become a level of their own.
- **Consequence:** with `changepoints` on, a lone outlier gets two false insights, each with a marker and a cue. `outliers` finds the same row correctly, once.
- **Not measured:** how often this happens on GEN-011's spikes, or how large a spike must be.
- **Evidence:** the `insights_changepoints` snapshot (`crates/engines/sonarithm-echometric/tests/insights.rs`), found while reviewing it
- **Evidence level / confidence:** EV-D / Moderate: one constructed series
- **Affects:** `detect/changepoints.rs`, ADR-0031
- **Papers:** none

### F-263 · Every live window takes the whole mix 20 dB down for half a second, and restarts every sounding voice

- **Date:** 2026-12-26 · **Phase:** C05 (affects B06-T07) · **Type:** engineering (render, live playback) · **Status:** resolved; confirmed by a run on 2026-12-26 at `dc94dfbc`, the commit before the fix: the mix fell by 17.2 dB between 40 and 100 ms after a swap, and the restarted bed differed from the unswapped one by 0.139 against a peak of 0.157. Resolved on 2026-12-26: the level in the C05 batch, the voices by the handover (both #545); the bed then differs from the unswapped one by less than 1 % of its peak through four windows
- **Statement:** live playback swaps in a new graph about once a second, and the new graph does not continue the old one's sound.
  - **The level:** `Player::swap` builds the graph with the start-up ramp on, and `Graph::adopt` does not carry the old graph's ramp over. So the master starts again at −20 dB and rises for 500 ms at each window, data included.
  - **The voices:** the old graph fades out over 20 ms while each event sounding at the playhead starts again in the new one, with a 5 ms fade-in and from phase 0. A glide restarts, a mallet note is struck again, and an earcon plays again from its beginning.
- **What follows once the ramp is fixed:** at 5 ms into a swap the new voice is at full level and the old one still at 85 %. In phase they sum to 1.85 times the level (+5.4 dB); in opposite phase they nearly cancel. Each graph has its own limiter and the sum has none, so near full scale the sum could pass the −1 dBTP ceiling (HS-02).
- **What holds:** every voice starts from and ends at silence, so there is no step, and `no_alloc.rs` already covers a swap without allocation.
- **Why the tests pass:** they check that a swap keeps the position and the play state, not what is heard.
- **Consequence for F-262:** its fix would make the monitoring bed audible, dipping and restarting every second, against sound-design §10.2. It waits for this one.
- **Proposed fix:** carry the ramp over in `adopt`; then hand the sounding voices to the new graph instead of restarting them.
- **Evidence:** `crates/sonarithm-render/src/graph.rs` (`adopt`, `resume`), `rt.rs` (`Processor::process`), `voice.rs` (`Voice::start`), `crates/sonarithm-audio/src/player.rs` (`swap`); the ignored tests `nfr_10_a_plan_swap_keeps_the_master_level` and `a_plan_swap_does_not_restart_a_sounding_glide`
- **Evidence level / confidence:** EV-C / Moderate (read, not run)
- **Affects:** B06-T07, SDR-23, SDR-35, NFR-10
- **Papers:** none

### F-262 · The monitoring soundscape is silent in a real compile, because it is built before the Score has a duration

- **Date:** 2026-12-26 · **Phase:** C05 (affects B06-T04) · **Type:** engineering (compiler) · **Status:** resolved; confirmed by a run on 2026-12-26 at `dc94dfbc`: a compiled Monitoring stream has a bed track with no glide. Resolved on 2026-12-26 (#545), together with F-263's voice handover; not yet heard by a person (HP-21)
- **Statement:** the compiler runs the context providers before it sets `header.duration`, which is still 0. SONOTRACE's provider uses that duration as the session's length, so its bed gets no glide and every event earcon falls outside the session.
- **Why the tests pass:** the unit tests and the `monitoring-soundscape` golden give the soundscape a duration themselves. No test compiles a Monitoring stream through the pipeline and looks for its tracks' events.
- **Consequence for C05-T04:** the insight cues must not assume from the mode that a soundscape sounds. RFC-0009's §3 amendment reads the Score's own earcons instead.
- **Proposed fix:** set the duration once from the data tracks before the context providers, and again after them; add a facade test of a Monitoring stream.
- **Evidence:** `crates/sonarithm-compiler/src/pipeline.rs` (`stages`), `crates/engines/sonarithm-sonotrace/src/monitor.rs` (`context_tracks`, `soundscape`)
- **Evidence level / confidence:** EV-C / Moderate (read, not run)
- **Affects:** B06-T04, SDR-35
- **Papers:** none

### F-261 · Change points cut every trend into a staircase; choosing the slope by PELT's own penalised cost removed it

- **Date:** 2026-12-06 · **Phase:** C05 · **Type:** engineering (detector design) · **Status:** new
- **Statement:** a02-closeout's re-check of #520 found that `changepoints` cut trends into a staircase.
  - **On exact lines:** an exact line has a difference MAD of 0, takes the zero-noise fallback, and was cut every `MIN_SEGMENT` rows. A 0..59 ramp gave 5, 10 … 55; 2x + 1 over 100 points gave 19 cuts; a 365-day counter gave 72.
  - **On the normal path:** noisy ramps were cut too, about 4.8 times per 100 points at slope 0.1 and σ = 1. A mean-shift model sees a ramp as a run of level shifts.
- **What did not work (HW-01, same sets):**
  - **A least-squares detrend:** it tilts the plateaus of a real step.
  - **The median first difference as the slope:** it varies so much on noise that it induced drifts of many σ. On the offset test, a flat series gained 10 cuts.
  - **The slope pooled within one pass's segments:** 351 false changes per 100 ramps. PELT places cuts where the noise makes pieces flattest, so the pooled slope is understated.
  - **Iterating it to a fixed point:** 176 false changes per 100 ramps.
- **Fix:** the slope is chosen the way PELT chooses segments.
  - **The candidates:** no slope, the least-squares line, and the iterated pooled slope (at most 8 passes, INFER).
  - **The choice:** whichever slope gives the least penalised cost (squared deviations from each segment's mean, plus the same penalty per cut). Ties keep no slope.
  - **The fallback:** with no measurable noise, it uses the smallest departure from the median difference, so an exact line has none.
  - **The score:** the level shift against the chosen line.
  - **The record:** the annotation records `trend` `penalised-choice`.
- **Measured after the fix (100 seeds, 100 points, σ = 1):**
  - **Noisy ramps (slope 0.1):** 30 false changes in all, against about 480 before the fix (the review's 4.8 per series), and against 17 on the same noise with no trend. Those 17 are what PELT's penalty lets through on any noise. So the trend still adds about 13 false changes per 100 ramps, the gap that remains.
  - **The slope penalty:** maint-decisions' review gave a fitted slope one more penalty (2026-12-06). Before that, the counts were 21 and 13. The penalty keeps level noise from picking a tiny slope, and the measured counts moved within the same order.
  - **GEN-012:** precision 0.9868 and recall 1.0, unchanged.
  - **Exact lines:** 0..59, 2x + 1 over 100 points and a 365-day counter all give none.
  - **A step of 10 on a ramp of 0.5 per row:** found at its row, with a shift of about 10.
- **Evidence:** `f_261_an_exact_line_has_no_change_points`, `f_261_a_step_on_a_ramp_is_found_against_the_line`, `f_261_a_noisy_ramp_has_few_false_change_points`, `c05_t03_changepoints_precision_and_recall_on_gen_012`.
- **Evidence level / confidence:** EV-D / Strong on generated sets with ground truth. Curved trends are not covered: a parabola is still cut, by design of a level-shift model.
- **Affects:** `detect/changepoints.rs`; `changepoints`' parameters.

### F-260 · Removing only the mean made a noisy trend look periodic; removing a least-squares line fixed it

- **Date:** 2026-11-28 · **Phase:** C05 · **Type:** engineering (detector design) · **Status:** new
- **Statement:** a02-closeout's review of #520 found that `periodicity` reported false periods on ordinary trending data.
  - **The method:** the autocorrelation removed only the series' mean. A trend's slowly decaying autocorrelation then had noise peaks above the 0.5 threshold.
  - **The size of it, in the review's simulation:** 100 points of 0.1·i + N(0, 1) gave a period in about 51 % of seeds ("period 11 rows, r = 0.62"). White noise gave 0 of 200, and a random walk 2 of 200.
  - **Why the tests missed it:** they used a noise-free ramp only.
- **Fix:** subtract the least-squares line over the row index before the autocorrelation (`detrended`, O(n)). If what the line leaves is below a 10⁻¹² share of the spread, it is a straight line's rounding residue, and the series is not periodic. The method is recorded as `detrended-autocorrelation`.
- **Measured after the fix (HW-01, 100 seeds each):**
  - **GEN-012 with a 25-point sine:** period found 100 of 100 (as before).
  - **GEN-012 noise alone:** 0 of 100 false alarms (as before).
  - **A noisy trend (GEN-011 with no spikes or sine, slope 0.1 per point, σ = 1, 100 points):** 0 of 100 false alarms. It joins the false-alarm set.
  - **The noisy-ramp unit test:** 200 seeds, at most 10 allowed.
  - **Agreement with augurs-seasons' periodogram:** still 50 of 50 GEN-012 series.
- **Also from the review:**
  - Trend-segment labels now use the same robust range as the turns (F-209). On humidity's sawtooth with one spike, every segment had been "flat".
  - `changepoints` takes the smallest step as the noise when the differences' MAD is 0, so a noise-free step is a change (INFER).
  - It centres values before its prefix sums, so an offset of 10⁸ adds no false changes.
  - Change points on GEN-012: precision 0.9868, recall 1.0 (unchanged).
- **Evidence:** `f_260_a_noisy_ramp_is_not_periodic`, `c05_t03_periodicity_on_gen_012` (with the noisy-trend set), `a_noise_free_step_is_a_change`, `a_large_offset_changes_nothing`, and the `two_series_annotations` snapshot with trend segments.
- **Evidence level / confidence:** EV-D / Strong for the noisy trend (a generated set with ground truth); Moderate for the zero-noise fallback (constructed cases, INFER).
- **Affects:** `detect/periodicity.rs`, `detect/trends.rs`, `detect/changepoints.rs`; `periodicity`'s and `trend-segments`' parameters.

### F-209 · One spike widened the extrema band until it hid every other reversal

- **Date:** 2026-11-28 · **Phase:** C05 · **Type:** engineering (detector design) · **Status:** new
- **Statement:** a02-closeout's review of #506 found that `extrema`'s hysteresis band was 10 % of the full value range, outliers included. One spike could therefore widen it past every real swing.
  - **The test series:** in `two_series`, humidity is a 1.5-unit sawtooth around 40 with one spike to 95. Its band was 5.5, so no reversal of the sawtooth counted.
  - **Fix:** the band is 10 % of the robust range, from the 5th to the 95th percentile (`RANGE_PERCENTILES`, INFER), or of the full range when that is zero, so a lone spike in a flat series is still a turn.
- **Measured effect:**
  - The humidity band falls to 0.15, and the sawtooth's turns appear: the reviewed `two_series_annotations` snapshot gains the humidity series' local extrema (rows 3, 4, 7, 8, 13, 15, 16, …).
  - GEN-001's reversal counts are still found exactly, and T03's trend-segment and change-point tests pass unchanged.
  - `f_209_one_spike_does_not_hide_the_reversals` holds a spike of 100 over swings of 5.
- **Evidence level / confidence:** EV-D / Moderate: constructed and generated series. The percentiles are INFER (ADR-0031), not measured on real data.
- **Affects:** `detect/extrema.rs` (`extrema` and `trend-segments` through `turns`); their annotations' parameters (`rangeLow`, `rangeHigh`).

### F-207 · Theil–Sen end lines find every end spike, but raise false alarms at ordinary ends to seven times the interior rate

- **Date:** 2026-11-28 · **Phase:** C05 · **Type:** engineering (detector design) · **Status:** new
- **Statement:** #507 asked whether the outliers' first and last values, which the symmetric moving median never judges (F-205), can be judged by predicting each from a Theil–Sen line through its next 10 values. Measured on GEN-011 (5 spikes of 8σ, noise σ = 1, 200 points), on flat, sloped (0.05 per row) and periodic (sine of amplitude 2) bases, on HW-01, with both halves reported.
- **End spikes found (spikes forced at both ends, 1000 seeds per base, 2000 end spikes):** `Skip` finds none, by design. `TheilSen` finds all of them (recall 1.0) on every base, the periodic one included, where the line's curvature error was the worry. End precision is 1.0 here by construction: with both ends spiked, every end finding is a hit.
- **False alarms at ordinary ends (the same bases and seeds, no end spikes, 2000 end values per base):** `Skip` gives 0. `TheilSen` gives 16 (0.80 %), 17 (0.85 %) and 18 (0.90 %) on the flat, sloped and periodic bases.
  - The interior's rate is about 0.12 % per value: some 240 false alarms in 198 000 interior values, from its precision of 0.930 to 0.955.
  - So the ends would be judged with about seven times the interior's false-alarm rate. A first run with 100 seeds had 1 false alarm per base and could not tell the two apart.
- **Interior:** recall 1.0 in every case. Its precision rises slightly with `TheilSen` (0.940 → 0.955 flat, 0.938 → 0.954 sloped, 0.930 → 0.945 periodic), because the judged end residuals enter the MAD.
- **Decision (rule 5, the coordinator's bar "ends at least as good as the interior"):** the recall half supports the change and the false-alarm half does not. So `END_FIT` stays `Skip`, and `TheilSen` stays an experimental option. Descriptions and the module documentation say the first and last values are not judged.
- **Evidence:** `f_207_outlier_ends_against_the_interior` (100 seeds in CI; the 1000-seed run was local, with only the seed count changed).
- **Evidence level / confidence:** EV-D / Moderate: one spike size (8σ) and one window (10). A smaller window, or a curvature term, might lower the end false alarms; not measured.
- **Affects:** `detect/outliers.rs` (`EndFit`, `END_FIT`, `END_WINDOW`; annotations record `endFit` and `endWindow`); GEN-011's `ends` and `slope` options.

### F-208 · The outlier detector's zero-MAD fallback called every small step in sparse or integer data an outlier

- **Date:** 2026-11-28 · **Phase:** C05 · **Type:** engineering (detector design) · **Status:** new
- **Statement:** a02-closeout's review of #506 found the fallback path of `outliers` (F-205) floods data where more than half the residuals are exactly 0.
  - **The fallback:** when the residuals' MAD is zero, the mean absolute deviation times √(π/2) stands in for it (Iglewicz & Hoaglin 1993). With few nonzero residuals, that scale is tiny.
  - **Sparse counts:** 60 days of incident counts, mostly 0 with seven 1s and a 2, gave 8 outliers (robust z 5.3 and 10.6).
  - **A flat integer reading:** 20 °C with two 21s gave both 21s (z 16).
  - **Fix:** on the fallback path only, a value is an outlier if its z exceeds 3.5 **and** its residual is at least `FALLBACK_SEPARATION` = 3 times the largest residual among the other values. Both cases above then give none, and a lone spike in a flat series (50 among 5s) is still found.
- **Why not a share of the value range (the review's suggestion):** the range includes the value being judged, so a lone step is 100 % of it in every case. The 21 among 20s, the 2 among 0s and 1s, and the 50 among 5s all score the same, and no share can keep the third while dropping the first two. Separation from the other residuals does.
- **Cost, stated exactly (a02-closeout's check):** in zero-MAD data, a spike is not reported whenever another residual is at least a third of its size. Two equal spikes in a flat series are one case. Another is daily counts of mostly 0 with a 12 and a 5: the 12 is less than 3 × 5, so neither is reported. Tests: `f_208_two_equal_spikes_in_a_flat_series_are_not_separated` and `f_208_a_spike_within_three_times_another_is_not_separated`. The normal path (a nonzero MAD), which F-205 measured, is unchanged.
- **Evidence:** the unit tests `f_208_a_flat_integer_series_with_small_steps_has_no_outliers`, `f_208_sparse_counts_have_no_outliers` and `a_zero_mad_falls_back_to_the_mean_absolute_deviation`. GEN-011's precision and recall are as before, since its noise never gives a zero MAD.
- **Evidence level / confidence:** EV-D / Moderate: a review finding with constructed cases. The factor 3 is INFER (ADR-0031), not measured on real sparse data.
- **Affects:** `detect/outliers.rs`; every `outliers` annotation's parameters (`fallbackSeparation`); ADR-0031's INFER list.

### F-206 · ECHOMETRIC's detectors read a field's whole column in table order, not the series each track plays

- **Date:** 2026-11-26 · **Phase:** C05 · **Type:** engineering (correctness) · **Status:** new
- **Statement:** PLOTSONA's review of #506 found that the first version of RFC-0009's `AnalysisRequest` grouped tracks by field and that ECHOMETRIC read each field's whole column in table order. NUMISONA instead plays each track's filtered rows, ordered by the substrate's time field.
  - **On DS-003:** three tracks each filter one region of a month-major table. The series the detectors saw zig-zagged between regions (99.2, 49.2, 38.8, 94.9, …), so `extrema` turned at almost every month, and the global maximum and minimum were found once across all three regions.
  - **Effect on listeners:** AUDAXIS links by field and row to the region that holds the row, so a listener on "north" would hear insights that its own sound contradicts. Any table not in time order is affected, even with one track.
  - **Fix:** one `AnalyzedField` per track, with the rows it plays in play order (`sonarithm_data::play_rows`: the filter's rows, stably sorted by the time field). Annotations carry their track, and AUDAXIS links by track first.
- **Evidence:** `a11y_23_each_region_has_its_own_maximum_on_its_own_track` (DS-003: each region's maximum is its own, on its own track and series); `rfc_0009_analyzed_rows_are_the_rows_each_track_plays` (`play_rows` equals the source rows of every note NUMISONA encodes, in order).
- **Evidence level / confidence:** EV-D / Strong: a review finding reproduced by a test on the gallery's own spec.
- **Affects:** RFC-0009 §1 (amended again); ADR-0014's amendment row; `CompilerData`; every ECHOMETRIC analyzer; AUDAXIS's insight links.

### F-205 · A robust z-score over a whole series misses spikes on a periodic base, and one inside small windows calls noise an outlier

- **Date:** 2026-11-26 · **Phase:** C05 · **Type:** engineering (detector design) · **Status:** new
- **Statement:** ECHOMETRIC's `outliers` detector (C05-T02) was planned as the robust z-score of Iglewicz and Hoaglin (1993), from the median and MAD of the whole series (ADR-0031). On GEN-011's labelled spikes (a sine of amplitude 2 over two periods, Gaussian noise σ = 1, five spikes of 8σ in 200 points; 100 seeds, 500 spikes), measured on HW-01:
  - **Over the whole series:** precision 1.0000 and recall 0.6580. The sine inflates the MAD, so a spike that runs against the base stays under the 3.5 threshold.
  - **Inside each 21-value window (the Hampel identifier):** precision 0.8657 and recall 0.9800, with 76 false positives. Twenty-one values estimate the MAD too loosely, and noise crosses 3.5.
  - **Adopted: the residual from a 21-value moving median, then one robust z over all residuals:** precision 0.9579 and recall 1.0000, with 22 false positives. The moving median removes the base, and the MAD comes from every value.
- **A second effect:** a window cut short at an end is not centred, so on a slope its median leaves every value near the end looking like an outlier. A unit test on a straight rise found it. Windows are therefore symmetric and shrink toward the ends, so the first and last values are never judged.
- **Limitation:** the first and last values of a series are never judged, so a spike in either is not reported. The detector's documentation says so, C05-T05's descriptions will, and judging the ends against a local trend is #507.
- **Not a result:** the threshold (3.5) and the window (21) are INFER (ADR-0031). No sonification study sets them, and the rates above are for GEN-011's defaults only.
- **Evidence:** `crates/engines/sonarithm-echometric/src/detect/outliers.rs`; `c05_t02_outliers_precision_and_recall_on_gen_011` (it asserts both rates ≥ 0.95 and prints the measured ones); `a_spike_against_a_slope_is_found`; the reference test `robust_z_scores_match_statrs` (statrs's medians, `crates/engines/sonarithm-echometric/reference`).
- **Evidence level / confidence:** EV-D / Moderate: measured on one synthetic generator. Real series with level shifts or seasonality need C05-T03's change points before outliers are trusted on them.
- **Affects:** ADR-0031's outlier method, which keeps the robust z but takes it over moving-median residuals; 07 ECHOMETRIC; the design-rules change log (2026-11-26).

### F-201 · A hole on a pole's steep slope was taken for a jump, because the sides were compared with a fixed tolerance

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (robustness) · **Status:** new
- **Statement:** The property test `poles_and_holes_are_never_missed` (CI on #438, Windows job 124726369301) found a hole at b = 2.0748585424618367 only 0.0042 from a pole at a = 2.0790137126487966, on a 3-sample grid. The scan reported it as a jump, with left −240.66171264649452 and right −240.66634618052169. The scan classifies a candidate by its one-sided limits, read at 10^-2 to 10^-8 grid steps, and called the sides different when they disagreed by more than a relative 1e-6. Beside a pole the slope is about 1/0.004² ≈ 60 000, so the two sides of a smooth point differ by about the slope times the probe distance, 2e-5 relative here, and the fixed tolerance failed. Now the sides also count as equal when their signed difference D(h), extrapolated to h = 0 through the two closest probes (a decade apart, D₀ = (10·D₆ − D₅)/9), is 0 to a relative 1e-6. To first order D(h) = D₀ + C·h, with D₀ = 0 at a hole and the jump at a jump. A first version judged the gap's size instead (fivefold smaller over two decades). Lane U's review showed that this drops a real jump: for `floor(x) + 1/(x − 2.0001)` at 101 samples, the gaps were 15, 0.6 and 0.84, because the slope term dwarfed the jump before the gap settled at it. A rule that only asks the gap to halve each decade fails too, with the pole 5e-5 away (gaps of about 63, 5.4 and 0.36). The extrapolated D₀ gives −1 in both cases. ADR-0028 is unchanged.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/scan.rs` (`closing`, `classify`); the tests `f_201_a_hole_beside_a_pole_is_not_a_jump` (the counterexample, pinned), `f_201_a_jump_beside_a_pole_is_still_a_jump` and `f_201_a_jump_on_a_steep_slope_stays_a_jump` (the review's repro, the 5e-5 case and a wide domain)
- **Evidence level / confidence:** EV-D / Strong (a reproduced property-test failure, with regression tests)
- **Affects:** C03-T02 (the scan), the function cues and the critical-point list

### F-200 · A function's glide is paced by row, so the rows CURVASONA inserts bend its timeline against x

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (timing, determinism) · **Status:** addressed (#441: function specs on x-linear time; F-202)
- **Statement:** After `main` (with #429) was merged into C03-T07, the CLI snapshot `quick_function` changed from cues at "1.689 to 6.303 seconds" to "1.691 to 6.301 seconds". It changed identically on HW-01 (Windows 11), on CI Windows and on CI macOS arm64, so it is not a platform difference. Applying #429 alone to the pre-merge branch reproduces it on one machine. The cause: the function spec's `pace: { duration: 8 s }` makes NUMISONA space the glide's rows evenly in time (8/1003 s, about 8 ms each, for the cubic's 1000 samples plus three critical-point rows), by row position, not by x. Every row the function source inserts at a critical point shifts the rest of the timeline by one step, so #429, which changed how many rows are inserted (F-194), moved the cues by about 2 ms. Each cue still sounds exactly when the glide reaches its point (tested bit for bit), but against x the cubic's cues sit 0.3 to 8 ms from (x − min)/(max − min) · T (the zero at √3: 6.301 s rather than 6.309 s). With `secondsPerUnit` pacing on `x`, every cue lands on its x-linear time exactly, but NUMISONA then ends the glide one unit late (9.333 s for 8 s), so that switch waits for a look at NUMISONA.
- **Evidence:** CI jobs 124721139173 (macOS) and 124721139250 (Windows); the tests `f_200_the_cubic_cue_times_are_pinned` and `f_200_each_earcon_sounds_at_its_rows_glide_breakpoint` in `crates/sonarithm/tests/functions.rs`; a local probe of the glide's breakpoints against x
- **Evidence level / confidence:** EV-D / Strong (measured on three platforms and reproduced by bisection)
- **Affects:** C03-T07 (`Function::spec`, `quick --function`), C03-T06 (the 40-curve gallery), the 04 §6.3 example; follow-ups for NUMISONA's `secondsPerUnit` tail and for x-linear function time
- **Papers:** none yet

### F-199 · CURVASONA's canonical form put a negative divisor in parentheses, which made it deeper than its source

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (robustness) · **Status:** new
- **Statement:** The fuzz target `expr_parse` (CI job 124637048464, on #429) found an expression that parses but whose canonical form does not: `4-x/` followed by 32 unary minuses and `4-1`. The parser counts one level of nesting per unary minus, so the input sits exactly at the depth limit of 32. The printer wrapped any negative divisor in parentheses (`x/(-4)`), although ADR-0028's grammar reads a divisor as a unary expression, so `x/-4` already means `x/(-4)`; the added parentheses were a 33rd level, and the canonical form failed with `SNR-ENG-402`. A divisor now prints with the multiplier's rule, so `x/-4` stays `x/-4` and the printer adds parentheses only where the grammar needs them, which the source text must then also have had. ADR-0028's grammar is unchanged; only the canonical spelling of a negative divisor changes.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/expr.rs` (`Node::print`); the test `f_199_a_divisor_at_the_depth_limit_reads_back`; the corpus seed `seed-regression-divisor-depth.txt`, replayed by `tests/fuzz_regressions.rs` on every run
- **Evidence level / confidence:** EV-D / Strong (a reproduced fuzz failure, with a regression test)
- **Affects:** C03-T01 (the expression facade), ADR-0028's canonical form
- **Papers:** none yet

### F-198 · An unboxed `Expr` was 19 KB, and sampling a function overflowed the CLI's 1 MB main-thread stack in debug builds

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (robustness) · **Status:** new
- **Statement:** exmex's compiled form (`FlatEx<f64>`) keeps its buffers inline, so CURVASONA's `Expr` was 19,296 bytes and `Calculus` (f, f′, f″) 57,888 bytes. A debug build copies these values through many frames. Sampling `x^3 - 3*x` needed between 768 KB and 1 MB of stack, and the facade's `read_function` between 1 and 1.5 MB, with no recursion involved. That overflowed the 1 MB main thread on Windows, where the CLI runs: both new CLI tests crashed with `STATUS_STACK_OVERFLOW`. Python calls run on the caller's thread, so they were exposed the same way. Boxing the compiled form makes `Expr` 136 bytes, and `read_function` then runs in 512 KB but not in 256 KB. Measured on HW-01 (Windows 11, debug build); release builds use less stack and were not measured.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/expr.rs` (`compiled: Box<Compiled>`); the test `a_function_reads_and_compiles_on_a_1_mb_stack`; stack probes at 256 KB to 4 MB during C03-T07
- **Evidence level / confidence:** EV-D / Strong (measured, one machine)
- **Affects:** C03-T07, every host that runs CURVASONA on a main thread (CLI, Python, the app's command thread)
- **Papers:** none yet

### F-197 · A registered context provider is recorded in every Score, so the facade adds CURVASONA only where a spec uses it

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (determinism, diagnostics) · **Status:** new
- **Statement:** The compiler's context stage records every registered context provider as a contributing engine, whether or not it adds a track, and it warns that context cues need AUDAXIS (`SNR-COMP-023`) only when no provider is registered. CURVASONA provides the `curvasona.cues` context track, so registering it for every compile in the facade (C03-T07) would have put `curvasona` into every Score header, changing every Score hash and golden snapshot, and would have hidden `SNR-COMP-023` from every CLI and Python compile that has no AUDAXIS. The facade therefore adds CURVASONA only to compiles whose spec uses it: a `function` source, an `audify` track, or `critical-points` in `analysis.detect` (its manifest's spec keys). Found by reading `pipeline.rs`, not measured; a compiler-level fix (record a provider only when it adds a track, and warn when no provider handles `context`) would change the app's Score headers and is left as a follow-up.
- **Evidence:** `crates/sonarithm-compiler/src/pipeline.rs` (`add_context`); `crates/sonarithm/src/api.rs` (`uses_curvasona`); the test `specs_that_do_not_use_curvasona_compile_without_it`
- **Evidence level / confidence:** EV-D / Strong (code reading, with a test)
- **Affects:** C03-T07, the facade's default engines, every later engine with a context provider

- **Papers:** none yet

### F-196 · An audification without `k` or `band` needs a target band, and no study gives one

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (sound default) · **Status:** new
- **Statement:** RFC-0001 lets `tracks[].audify` be omitted ("`k` computed from the data band"), and SDR-31 computes k "from the data band to a target audio band", but neither names the target. C03-T05 needs one, so it maps the top of the series' band (fs/2) to 4 kHz. This follows ED-06's reasoning (keep the main energy below about 4 kHz, which survives high-frequency hearing loss and small speakers, A11Y-14); it is not measured. It is recorded as SDR-44 (`INFER`, experimental) until a listening study (HP-21 or a later experiment) tests it against alternatives such as 2 kHz or 8 kHz.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/audify.rs` (`DEFAULT_TOP_HZ`) and the test `sdr_44_infer_the_default_k_puts_the_top_of_the_band_at_4_khz`; design-rules SDR-44
- **Evidence level / confidence:** EV-D / Weak (an extrapolation)
- **Affects:** SDR-31, SDR-44, C03-T05
- **Papers:** none yet

### F-195 · Audification resamples with a deterministic windowed-sinc, because rubato's FFT path is not bit-identical across CPUs

- **Date:** 2026-11-01 · **Phase:** C03 · **Type:** engineering (determinism) · **Status:** new
- **Statement:** RFC-0007 §3 planned to resample audified series with rubato at plan time. Golden audio relies on renders being bit-identical on Windows, Linux and macOS (F-039, ADR-0013), and rubato's fixed-ratio resamplers use FFTs through realfft and rustfft, which choose AVX, SSE or NEON code at run time, so their rounding can differ between x86 and ARM machines (TODO(verify) by rendering the same plan on both). `sonarithm_render::resample` is a windowed-sinc interpolator (Blackman window, 16 taps a side at unity, widened to low-pass at the output's Nyquist when downsampling, at most 4096 a side), computed with `libm` and IEEE arithmetic only, normalized per output sample and clamped to [−1, 1]. It is slower than an FFT resampler (about 2·16/min(1, ratio) multiply-adds per output sample), acceptable for at most 2^22 samples on a worker thread. rubato stays licence-checked (C03-T01) should a deterministic mode be needed later. The audifier voice then reads the buffer with linear interpolation at the transport speed, so speed changes and seeks need no new resampling on the audio thread.
- **Measured (2026-11-01, HW-01, Windows 11, debug build, local):** a 440 Hz tone resampled from 8 kHz, 96 kHz and 44.1 kHz to 48 kHz measured 440.000, 439.000 and 439.000 Hz by rising zero crossings over one second (the method resolves 1 Hz); a 20 kHz tone at 96 kHz resampled to 16 kHz kept a peak of 6.0e-7 of 0.5 (about −118 dB). Linux and macOS values: TODO(verify) from CI.
- **Evidence:** `crates/sonarithm-render/src/resample.rs` and its tests (`sdr_31_resampling_keeps_the_tone`, `downsampling_removes_what_the_output_cannot_hold`); `crates/sonarithm-render/src/graph/tests.rs` (`sdr_31_an_audified_sine_plays_the_expected_tone`); the C03-T05 PR
- **Evidence level / confidence:** EV-D / Moderate (the SIMD rounding difference is inferred from rustfft's design, not measured)
- **Affects:** RFC-0007 §3, 06 (audifier row), C03-T05, C03-T06
- **Papers:** none yet

### F-194 · A zero of a guard exactly on a grid point hid a second zero in the next grid step

- **Date:** 2026-10-31 · **Phase:** C03 · **Type:** engineering (correctness) · **Status:** new
- **Statement:** The property test `poles_and_holes_are_never_missed` failed on an unrelated PR's CI run (41224538690): with a pole at x = 0 and a hole at b in (0, 4), on the coarsest grid -4, 0, 4, the scan found the pole and missed the hole. The guard `x(x - b)` is exactly 0 at the grid point 0 and positive at -4 and 4, so the second zero has no sign change on the grid, and the dip search skipped grid points where the guard is 0. The zero finder of `critical` shared the gap (`x*(x - 1)` on the same grid). Both intervals beside an exact zero are now searched like a dip. Searching beside an exact zero then found some features a float step from a grid point, so the source added near-duplicate rows: extra breakpoints in a glide (the `a_parabola_score_snapshot` diff, which was refused rather than accepted) and an inflection hidden from the analyzer's recompute by two rows at almost the same x. Rows within 1e-9 of the domain width are now one row, keeping a pole or hole, else the grid point; duplicate features are merged within each kind; and a run of undefined samples within a float step of a pole or hole counts as that point. Earlier random runs passed because an exact zero on the grid needs a pole at a grid point, which proptest's shrinking towards 0 finds and uniform sampling rarely does.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/scan/tests.rs` (`a_zero_on_the_grid_does_not_hide_a_second_one_beside_it`), `src/critical/tests.rs` (`a_zero_on_the_grid_does_not_hide_its_neighbour`); `scan::dips`
- **Evidence level / confidence:** EV-C / Strong (reproduced)
- **Affects:** C03-T02, C03-T03 (fixed in this PR)

### F-193 · NUMISONA's glide `src` ranges include their last row, against `RowRange`'s one-past-the-end contract

- **Date:** 2026-10-31 · **Phase:** C03 · **Type:** engineering (correctness) · **Status:** superseded by F-203
- **Statement:** C03-T04's cue track found no cue times at all: it expected one glide breakpoint per row of the glide's `src` range, but a glide over rows 0 to 120 has 121 breakpoints with `src` 0..120. `sonarithm_core::RowRange` documents `end` as "one past the last row", so NUMISONA's glide ranges stop one row short (the next glide, after an empty row at a pole, starts at 121). CURVASONA's cue track now accepts both forms. Other readers of glide `src` (AUDAXIS's point placement, linked selection in the app, the scrub preview) may assume the documented contract and miss the last row of each glide. Fixing NUMISONA changes every Score snapshot with glides, so it needs its own PR with the snapshot updates; it is outside C03.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/cues.rs` (`row_times`); a compile of `1/(x^2 - 4)` with 401 samples gives glides with `src` 0..120, 121..280, 281..401 and 121, 160, 121 breakpoints; `crates/sonarithm-core/src/ids.rs` (`RowRange::end`)
- **Evidence level / confidence:** EV-C / Strong (reproduced)
- **Affects:** NUMISONA's glide encoder (A06), every reader of `Glide::src`, C03-T04

- **Papers:** none yet

### F-192 · exmex's symbolic derivatives overflow the stack on allowed input, so CURVASONA differentiates on its own tree

- **Date:** 2026-10-31 · **Phase:** C03 · **Type:** engineering (security, correctness) · **Status:** new
- **Statement:** C03-T03's tests aborted with a stack overflow (Windows, debug build, 2 MB test threads). On a 2 MB thread, exmex 0.21.0's `partial` overflowed on the first derivative of `x*(x*(…(x)…))` nested eight deep, well inside CURVASONA's limits (depth 32, 512 nodes), and on the second derivative of `exp(-x^2) * cos(3*x)`, whose first derivative is only 89 characters long. A stack overflow aborts the process and cannot be caught, so an expression in a spec or a project could crash the app or the CLI. C03-T01's code had this path on `main`, but nothing shipped reached it (the crate is unpublished and not in the facade yet). exmex's parsing and evaluation of the lowered form stayed safe up to 1600 nested parentheses on a 1 MB thread. CURVASONA now computes derivatives itself on its parse tree, with simplification and a node budget charged while the derivative is built (8192 nodes; input depth 128, result depth 256), and keeps exmex for evaluation only. A bonus: `abs`, `floor`, `ceil`, `round`, `trunc`, `cbrt` and `atan2` now have symbolic derivatives, so only `min` and `max` fall back to numerical ones. The first version of CURVASONA's own derivative also overflowed a 1 MB thread on a 256-factor product (quadratic growth before the size check), which the budget charged during construction fixed.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/expr/tests.rs` (`deep_derivatives_run_on_a_small_stack`, on a 1 MB thread); the fuzz target `expr_parse` now takes second derivatives; the C03-T03 PR
- **Evidence level / confidence:** EV-C / Strong (reproduced on a fixed stack size)
- **Affects:** C03-T01 (fixed in C03-T03), 07 CURVASONA, supply-chain-and-licensing (exmex row), 12 §6
- **Papers:** none yet
- **Draft upstream issue (for the owner to file; not posted):**

  > **Title:** `partial` overflows the stack on shallow expressions
  >
  > With exmex 0.21.0 (`partial` feature), `FlatEx::<f64>::parse("x*(x*(x*(x*(x*(x*(x*(x*(x))))))))")?.partial(0)` overflows a 2 MB thread stack (Windows, debug build), as does taking `partial(0)` twice of `exp(-x^2)*cos(3*x)`, whose first derivative unparses to 89 characters. Parsing and evaluating the same expressions work on a 1 MB stack, even with 1600 nested parentheses. A stack overflow aborts the process, so an application that differentiates user input cannot recover. A depth limit, or an iterative `to_deepex`/`partial`, would avoid it. A reproduction runs `partial` inside `std::thread::Builder::new().stack_size(2 << 20)`.

### F-191 · Insight labels are read as data names, so CURVASONA's critical-point labels are English

- **Date:** 2026-10-31 · **Phase:** C03 · **Type:** engineering (accessibility, localization) · **Status:** new
- **Statement:** AUDAXIS announces an insight as the catalogue word "Insight" followed by the annotation's label, which the composer treats like a series name: data, read as written (announce.ftl header). That fits labels that come from the data, but CURVASONA's labels name kinds of point ("local maximum", "vertical asymptote", "hole"), so in another locale a listener would hear the word "Insight" translated and the kind of point in English. C03-T03 keeps the labels as short, stable English phrases and adds no catalogue messages, because the core `Annotation` has no field for a message ID and adding one changes a core type every engine shares. Mapping analyzer labels to catalogue messages (for CURVASONA's and ECHOMETRIC's insights alike) belongs with the B07 locale work or an RFC for annotation kinds.
- **Evidence:** `crates/engines/sonarithm-audaxis/src/announce/compose.rs` (the `NavKind::Insight` arm); `crates/sonarithm-i18n/locales/en-US/announce.ftl` (header); `sonarithm_curvasona::critical::FeatureKind::label`
- **Evidence level / confidence:** EV-C / Strong (source)
- **Affects:** C03-T03, C05 (ECHOMETRIC insights), B07 (locales), A11Y-24
- **Papers:** none yet

### F-190 · exmex alone reads -2^2 as 4, so CURVASONA parses expressions itself

- **Date:** 2026-10-31 · **Phase:** C03 · **Type:** engineering (correctness, security) · **Status:** new
- **Statement:** Reading exmex 0.21.0 for C03-T01 showed three differences from school maths that a blind maths teacher would hear as wrong answers: unary operators bind tighter than every binary one, so `-2^2` evaluates to 4 and `-x^2` is a parabola opening upwards; `signum(0)` is 1 (Rust's `f64::signum`); and `log` is the natural logarithm, where many school books mean base 10. exmex also has no symbolic derivative for `abs`, `floor`, `min`, `max`, `cbrt` or `atan2`, and its number syntax has no exponents. CURVASONA therefore reads the expression with its own parser (ordinary precedence, `^` right-associative, a closed set of names, length, depth and node limits) and hands exmex only a form with every operation in parentheses and numbers it can read, so exmex evaluates and differentiates but never decides what the text means. `log` is refused with a hint, `sign` is left out, and `dy` falls back to central differences where exmex has no derivative (`SNR-ENG-405`). The facade also keeps exmex, a single-maintainer crate (tech-stack: Trial), replaceable without changing the language.
- **Evidence:** `crates/engines/sonarithm-curvasona/src/expr/tests.rs` (`exmex_alone_reads_minus_two_squared_as_four`, `precedence_follows_ordinary_maths`, `canonical_form_round_trips_and_lowering_keeps_meaning`); exmex 0.21.0 `src/lib.rs` ("unary operators always have higher priority") and `src/operators.rs`
- **Evidence level / confidence:** EV-C / Strong (source and tests)
- **Affects:** C03-T01, 07 CURVASONA, A11Y-28, FR-009, the teacher pilot's tasks (C03-T09)
- **Papers:** none yet

### F-176 · Two CI-only test flakes came from React Aria acting a frame or an event later than the tests assumed

- **Date:** 2026-10-31 · **Phase:** B01, B02 · **Type:** engineering (testing) · **Status:** new
- **Statement:** (1) React Aria's `FocusScope` returns the focus to the opener in the animation frame after a dialog unmounts, so an E2E test that read the focused element right after the dialog was hidden failed on WebKit in CI (run 41158576905), though it passed locally. (2) After Escape closes a tooltip through React Aria's document listener, the trigger still counts as focused, because that listener stops the event before the trigger sees it. Any pointer entering the trigger then opens a new tooltip at once. A local experiment confirmed that one `pointerenter` after Escape reopens it. The `Icon Only` story checked for "no tooltip" and failed in every theme across five CI runs on 2026-10-30 and 2026-10-31, though Escape had worked. Where the stray pointer event comes from on the runner is not known.
- **Evidence:** `apps/desktop/e2e/audio.spec.ts` (`fr_118_preferences_choose_the_device_and_set_the_volume_by_keyboard`, which now polls); `packages/ui/src/components/Button.stories.tsx` (`IconOnly`, which now waits for the tooltip's removal); React Aria 3.53.1 `FocusScope` and `useTooltipTrigger`
- **Evidence level / confidence:** EV-C / Strong for the mechanisms (source and the local experiment); Weak for the pointer event's origin in CI, TODO(verify) if the story fails again
- **Affects:** testing-strategy §12 (browser tests): read focus and overlay state with polling or observers, not one read after an overlay closes
- **Papers:** none yet

### F-177 · React Aria's Table cannot say a row's place in a million, so the row number is content

- **Date:** 2026-10-31 · **Phase:** B04 · **Type:** engineering (accessibility) · **Status:** new
- **Statement:** React Aria Components' Table builds a collection node for every row and sets `aria-rowcount` and `aria-rowindex` from that collection (react-aria 3.53.1, `useTable` and `useTableRow`), with no override. A million-row table cannot be one collection, and patching the attributes would be hand-rolled ARIA that React Aria rewrites. The data table holds windows of 1,000 rows from `table_page` and puts each row's number in the whole table in a row-header column, so screen readers announce the true position as content while `aria-rowcount` counts the window. A visible and politely announced range ("Rows 1,001 to 2,000 of 1,000,000") and whole-table moves (window edges, Primary+Home/End, "Go to row…") keep the user's place.
- **Evidence:** `apps/desktop/e2e/table.spec.ts` (Chromium and WebKit); `apps/desktop/test/table-paging.test.ts`; the coordinator's decision of 2026-10-31
- **Evidence level / confidence:** EV-C / Strong for the constraint. How NVDA, JAWS, VoiceOver and Orca read a window's row count next to the row-number header is TODO(verify) in the owner's walkthroughs (HP-07, HP-08)
- **Affects:** B04-T05, A11Y-03, A11Y-24, FR-046, keyboard-and-navigation §5.6, 09 §3; B04-T06 (the focused row as the shared cursor)
- **Papers:** none yet

### F-178 · Two meanings of "latency calibration" in the code: a replacement and an added offset

- **Date:** 2026-10-31 · **Phase:** B04 · **Type:** engineering · **Status:** new
- **Statement:** ADR-0016 says the calibration is used for the playhead "instead of trusting the backend's reported latency", and ADR-0017's `outputLatencyS` takes the calibrated latency in place of the backend's. A05's `sonarithm_audio::LatencyCalibration`, which no code uses, instead stores an offset *added* to the engine's predicted time. B04-T04 stores the measured total output latency per device (`audio.calibratedLatencyS`) and uses it as a replacement. A loopback self-test (A05, Windows) must therefore report the total latency, the key-press-to-onset value of ADR-0016's confirmation step 3, not the difference from cpal's estimate.
- **Evidence:** `crates/sonarithm-audio/src/calibration.rs` (`heard_at` adds the offset); `crates/sonarithm-app/src/transport.rs` (`anchor`); ADR-0016 §Decision
- **Evidence level / confidence:** EV-C / Strong (source)
- **Affects:** ADR-0016 confirmation step 3; a future loopback self-test that fills the setting; `LatencyCalibration` (to retire or re-document when the self-test lands)

### F-185 · The render manifest refuses unknown fields, so even an optional field needs a new manifest version

- **Date:** 2026-10-31 · **Phase:** C02 · **Type:** engineering · **Status:** new
- **Statement:** RFC-0006's first draft added `experimental` to the render manifest as an "additive" field and kept manifest version 1, on the assumption that readers ignore fields they do not know. Checking the code before acceptance showed otherwise. Every manifest type is `deny_unknown_fields`, and `MANIFEST_VERSION` is documented to change with any change to the serialized form. So a reader built before the change would refuse a manifest carrying the field. The manifest became version 2 (RFC-0006 Q6). The field is left out when no experiment is on, so such a manifest still matches the version 1 schema once its version number is set to 1, and the version 2 reader still reads version 1 manifests. The same strictness applies to every other strict format (spec, project, correction file): an RFC that calls a field "additive" should name the reader behaviour it relies on.
- **Evidence:** `crates/sonarithm-export/src/manifest.rs` (`deny_unknown_fields`, `MANIFEST_VERSION`); `crates/sonarithm-export/tests/manifest.rs` (`manifest_version_2_records_experiments_and_version_1_still_reads`); RFC-0006 §4 and Q6
- **Evidence level / confidence:** EV-C / Strong (code and test)
- **Affects:** ADR-0013, RFC-0006, ADR-0027, 06 §7; RFC template ("Affects" should name reader strictness)
- **Papers:** none yet

### F-210 · A POSIX "C" locale stopped the desktop app before its code ran

- **Date:** 2026-11-01 · **Phase:** B04 · **Type:** engineering (portability) · **Status:** new
- **Statement:** On CI's Linux runner (`LANG=C`), the desktop smoke run hung until the step limit. The smoke watchdog (#436) then reported "page error before the smoke run started: RangeError: invalid language tag: C". WebKitGTK reports the process locale as `navigator.language`, and uPlot 1.6.32 runs `new Intl.NumberFormat(navigator.language)` at module scope (`dist/uPlot.esm.js:442`). "C" is not a BCP 47 tag, so loading uPlot threw, and with it the whole module graph, before any SONARITHM code ran. Any Linux user with `LANG=C` or `POSIX` would hit it; Windows and macOS report valid tags.
- **Fix:** `normalizeLocale` (`@sonarithm/i18n`) maps C and POSIX (with any `.encoding` or `@modifier`) and anything `Intl.getCanonicalLocales` rejects to the fallback locale, and turns POSIX names such as `en_US.UTF-8` into tags. `createLocalizer` uses it. The desktop's first import (`apps/desktop/src/locale.ts`) replaces an invalid `navigator.language` and `languages` before any other module runs.
- **Evidence:**
  - `packages/i18n/test/locale.test.ts`
  - `apps/desktop/test/locale.test.ts`
  - `apps/desktop/test/uplot-locale.test.ts`, which loads uPlot with `navigator.language` "C": a `RangeError` without the shim, a clean load with it.
  - `apps/desktop/e2e/locale.spec.ts`, which reproduces CI's error without the fix and passes with it, in Chromium and WebKit.
  - #436's smoke-run report.
- **Evidence level / confidence:** EV-C / Strong (reproduced and fixed). The WebKitGTK behaviour is inferred from the CI report; TODO(verify) on a desktop Linux with `LANG=C` (HP-02).
- **Upstream:** uPlot's module-scope `Intl.NumberFormat(navigator.language)` (1.6.32, `uPlot.esm.js:442`) could be reported upstream: guard the tag, or create the formatter lazily. Whether to open a public issue is the owner's decision.
- **Affects:** B04-T06, any library that reads `navigator.language` at import; 12 §5 (locales); B07-T07 (the locale setting must pass through `normalizeLocale`)
- **Papers:** none yet

### F-179 · uPlot's drag selection missed in WebKit because it positions from a cached box

- **Date:** 2026-11-01 · **Phase:** B04 · **Type:** engineering · **Status:** new
- **Statement:** B04-T07's first drag-to-zoom used uPlot 1.6.32's cursor drag selection. It zoomed in Chromium, but in Playwright's WebKit a drag across the plot selected nothing. uPlot computes the selection from a bounding box it caches and refreshes only on its own resize, scroll and enter events; after a layout shift the cached box no longer matched the plot. The drag is now SONARITHM's own: pointer events on uPlot's overlay, positioned from `getBoundingClientRect()` at each event, with pointer capture. That works in Chromium and WebKit. uPlot's cursor stays off, which also keeps the hover readout out (DL-X11).
- **Evidence:** `apps/desktop/e2e/plot.spec.ts` (`a11y_26_a_drag_zooms_and_does_not_move_the_cursor`, Chromium and WebKit); `packages/viz/src/Plot.tsx`
- **Evidence level / confidence:** EV-C / Moderate. The cached-box cause is inferred from uPlot's documented behaviour and the fix; WebKitGTK and WKWebView inside Tauri are untested (TODO(verify), B04-T08)
- **Affects:** B04-T07, A11Y-26; any later uPlot interaction (B04-T08 traces in three webviews)
- **Papers:** none yet

### F-221 · Voice steals came from playback speed and double seeks, not from short notes at 1×, and a steal clicked by up to 0.29

- **Date:** 2026-11-01 · **Phase:** B04 (render, A05 code) · **Type:** engineering (real-time audio) · **Status:** new
- **Statement:** #443 (from F-211) inferred two ways a playback voice pool could overflow and a stolen voice click. Reproduced on main:
  - **Short notes.** The first path does not happen at 1×: the planner already stretches every note to two ramps, and the pool is sized from those lengths. It happens at higher speed. At 4×, a note plays four times shorter while its 5 ms ramps do not, so 2 ms notes 3 ms apart stole 12 voices.
  - **Double seek.** A second seek 1 ms into a seek crossfade stole one voice. Replacing the voice outright stepped the output by 0.293, over twice the sine's own largest step.
- **The fix:**
  - **Sizing:** pools count each voice's sounding length at the fastest supported speed, at least two ramps × 4, so no Score steals at any speed. Each track is capped at 256 voices of polyphony (pool ≤ 512 × 520 bytes ≈ 266 KB), the most events a seek restarts.
  - **Steal choice:** a voice already fading out goes first.
  - **De-click:** a steal adds the stolen voice's last output to the track's bus and fades it to zero over 5 ms. That needs no extra voice and no allocation.
- **Result:** both reproductions pass. A forced steal (a pool of one voice) and a pathological track (0.5 ms notes every 0.05 ms, about 800 deep at 4×, past the cap) steal without stepping the output. The golden-audio cases and the replication gallery are unchanged at 1×.
- **Evidence:** `crates/sonarithm-render/src/graph/tests.rs` (`issue_443_short_notes_are_not_stolen`, `issue_443_a_seek_inside_a_crossfade_does_not_click`, `issue_443_a_stolen_voice_fades_instead_of_clicking`, `issue_443_the_polyphony_cap_holds_and_steals_stay_smooth`); `crates/sonarithm-render/tests/no_alloc.rs` (`rt_voice_steals_never_allocate_on_the_audio_thread`); `cargo xtask golden` (every case identical) and `cargo xtask replication` (86 files match)
- **Evidence level / confidence:** EV-C / Strong for the reproductions and the fix (tests); the de-click's audibility was not judged by ear, only by the size of the output step
- **Affects:** F-211, #443, 05 §5 (pool sizing), 06 §3 (voices), PB-03 (bigger pools for dense short-note tracks: allocation and the render loop scan every voice of a pool for activity, so a capped 512-voice pool costs a scan of 512 flags per segment; not measured)
- **Papers:** none yet

### F-220 · A glide paced by `secondsPerUnit` held its last value for a whole time-field unit, not one point's spacing

- **Date:** 2026-11-01 · **Phase:** C03 (found), A06 code · **Type:** engineering · **Status:** new
- **Statement:** NUMISONA holds a glide's last value for one step between points, so the last value is heard (A06-T04, #151). Under `pointsPerSecond` and `duration` that step is the spacing, 1/rate or duration/n. Under `secondsPerUnit` the encoder used one unit of the time field instead, which equals the spacing only when points sit one unit apart. A CURVASONA function sampled 1003 times over x = −3…3 at 4/3 s per unit therefore ended at 9.333 s, a whole unit (1.333 s) after its last point at 8 s (#440). The hold is now the mean spacing of the points in time-field units times the seconds per unit (one unit for a single point), so that glide ends about 8 ms after its last point (computed, 6/1002 × 4/3 s). The spacing is taken in units before scaling, so data one unit apart keeps a hold of exactly one unit. Nothing in the replication gallery, the golden-audio cases or the Score snapshots changed. Notes were never affected: a note's length is its `duration` channel. No doc or ADR had defined a one-unit hold; doc 07 (NUMISONA) now states the rule for every pace.
- **Evidence:** `crates/engines/sonarithm-numisona/tests/encode.rs` (`glides_hold_one_point_spacing_under_seconds_per_unit`); `cargo xtask replication` (all 86 generated files match) and `cargo xtask golden` (every case identical) after the fix; #440
- **Evidence level / confidence:** EV-C / Strong (code and tests)
- **Affects:** 07 NUMISONA (timing), RFC-0001 §5 pace (`secondsPerUnit`), #441 (CURVASONA's function specs on x-linear time, which this unblocks)
- **Papers:** none yet

### F-212 · PB-08's script time is over budget on every CI webview, by 14 times under Xvfb

- **Date:** 2026-11-01 · **Phase:** B04 · **Type:** performance · **Status:** new
- **Statement:** The desktop smoke check `pb-08-dense-layer` redraws a 1M-point dense line in the app's own webview. In #439's CI runs at `e1f0fedf`, no webview met the 8 ms per-frame script budget:
  - WebView2: p95 15.6 ms debug, 13.7 ms release.
  - WKWebView: p95 26 ms debug, 21.0 ms release.
  - WebKitGTK under Xvfb: p95 110 ms debug, 87 ms release.
  The playhead held 59–64 fps everywhere.
- **Reading:**
  - The runners are shared and have no GPU, so these are upper bounds.
  - Xvfb in particular draws WebGL in software even though `backend` reports webgl2. It is not a WebKitGTK figure.
  - The playhead is unaffected because it moves by transform, not by redrawing.
  - Whether a real GPU meets the budget is the HW-01 run (owner, #129) and, for Linux, HP-02. Until then PB-08 stays unconfirmed, not failed.
- **Evidence:** the `smoke.json` printed in the job logs ([debug](https://github.com/DuhItzAniket/SONARITHM/actions/runs/41267649561), [release](https://github.com/DuhItzAniket/SONARITHM/actions/runs/41267649558)), benchmarks-log rows "B04 (B04-T08)".
- **Evidence level / confidence:** EV-C / Moderate. Measured, but on runners unlike the target hardware.
- **Affects:** PB-08, B04-T08, B04-T02 (dense layer); 09 §3
- **Papers:** none yet

### F-211 · A stolen voice is replaced at once, so a steal clicks

- **Date:** 2026-11-01 · **Phase:** B03 · **Type:** engineering (real-time audio) · **Status:** new
- **Statement:** At a full voice pool, `VoicePool::allocate` steals the oldest voice, and `Voice::start` replaces it whole (`*self = Self { .. }`, `crates/sonarithm-render/src/voice.rs:410`). Nothing fades it, so its output drops to 0 in one sample: a click. The B03-T09 point cue reaches this whenever more than 4 cues overlap (key repeat). Playback voices are sized per Score at twice the exact event overlap, but two paths still reach a steal:
  - **Notes shorter than two ramps.** A voice sounds at least 2 × `MIN_RAMP` = 10 ms, while the overlap count uses planned event lengths. Specs may set durations that short; the spec property tests generate them from 1 ms.
  - **A seek inside a 10 ms seek or loop crossfade.** This needs up to 3 × the overlap, against a pool of 2 ×.
- **Fix:**
  - Cues: 8 preallocated slots with at most 4 sounding, and the oldest fades over its ramp, in the point-cue PR (06 §3).
  - Playback: issue #443. Count each event's sounding length in `polyphony()`, and fade stolen voices.
- **Evidence:** code reading (`voice.rs` `Voice::start` and `VoicePool::allocate`; `plan/build.rs` `polyphony`; `graph.rs` `SEEK_FADE`). Neither path is reproduced yet: TODO(verify), with a test that sees `GraphStats::stolen > 0` and a golden check of the step at the steal sample.
- **Evidence level / confidence:** EV-D / Moderate. Inferred from the code, not measured.
- **Affects:** B03-T09 (point cue), A05 render voice pools, 06 §3 and §5
- **Papers:** none yet

### F-222 · A minor release of arrow moved every data fingerprint, because the fingerprint hashes arrow-ipc's bytes

- **Date:** 2026-11-26 · **Phase:** maintenance (A04 code) · **Type:** engineering (determinism) · **Status:** resolved (RFC-0008, fingerprint scheme 2; see F-240)
- **Statement:** Fixing main's `cargo deny` failure (RUSTSEC-2026-0442 in arrow-data) bumped arrow from 60.0.0 to 60.2.0, a minor release. Every data fingerprint changed although no data did.
  - **Why:** `sonarithm_data::fingerprint` hashes the Arrow IPC stream that `arrow_ipc::writer::StreamWriter` writes from a canonical copy of the table (`crates/sonarithm-data/src/fingerprint.rs`), so the digest depends on arrow-ipc's encoder as well as on the values.
  - **What moved:** the two pinned corpus digests, 16 insta snapshots (CLI 1, CURVASONA 1, NUMISONA 7, PLOTSONA 6, facade 1), 3 golden Scores and the parity Score (`data_fingerprint` only), and 98 lines of the replication gallery (each record's `data.fingerprint` and the `releaseIndependentHash` that covers it).
  - **What did not:** golden audio (all 10 cases identical) and the parity WAV hash.
  - **Why it matters:** the module doc expected this for an Arrow upgrade, but in a minor release it turns a security fix into a re-record of every provenance record, and render manifests from older builds no longer match the same data (ADR-0013). Which arrow-ipc change altered the bytes was not traced.
- **Evidence:** `crates/sonarithm-data/tests/fingerprints.rs` (`corpus_fingerprints_are_pinned`, `loaded_tables_with_inference_are_pinned`); the re-recorded files in the deny-fix PR; #469 (a value-based fingerprint proposal)
- **Evidence level / confidence:** EV-C / Strong (every changed record checked: only fingerprints and the hashes that cover them moved)
- **Affects:** 03 §2 (`Fingerprint`), ADR-0013, F-071; every render manifest and golden or replication record; #469
- **Papers:** none yet

### F-223 · The arrow upgrade made every earlier project with embedded data unopenable, because the reader refused a fingerprint mismatch as damage

- **Date:** 2026-11-26 · **Phase:** maintenance (B05 code) · **Type:** engineering (compatibility) · **Status:** fixed (RFC-0002 §13, #476); linked data resolved by RFC-0008 (project format 1.2)
- **Statement:** After #470 moved every data fingerprint (F-222), opening a project saved by an earlier build failed with `SNR-APP-032` ("an embedded dataset does not match its fingerprint") whenever it embedded data. Its linked datasets reported `SNR-APP-034` and stayed unavailable.
  - **Why:** the B05-T04 reader compared each embedded dataset's recomputed fingerprint with the manifest's and treated a difference as damage. The member's SHA-256, checked first (RFC-0002 §6), already proves the bytes are the saved ones, so the comparison could only fail because the fingerprint computation changed.
  - **Who was affected:** only projects saved by the desktop app built from `main` between #283 (2026-10-25) and #470 (2026-11-26), including the nightly tester bundles. None of 0.1.0-alpha's published artifacts writes projects (the CLI and the Python package have no project API, and `sonarithm-app` was not published).
  - **Fix:** a mismatch after a verified member hash is now the warning `SNR-APP-093`, and the next save records the new fingerprint. Linked data is unchanged, because the format records no hash of a linked file; that waits for #469.
- **Evidence:** `crates/sonarithm-app/src/project.rs` (`embedded`); `crates/sonarithm-app/tests/projects.rs` (`a_project_fingerprinted_by_an_older_build_opens_and_saves_the_new_fingerprint`, with a fixture written by the pre-#470 build); #476
- **Evidence level / confidence:** EV-C / Strong (reproduced with a fixture saved by the pre-#470 build)
- **Affects:** RFC-0002 §6 and §13, ADR-0018, F-222, #469 (the scheme change would otherwise do this again for linked data)
- **Papers:** none yet

### F-224 · The data layer read Arrow's large and view string layouts differently from plain strings in four places

- **Date:** 2026-11-26 · **Phase:** maintenance (A04 code) · **Type:** engineering (consistency) · **Status:** fixed (RFC-0008 §10 step 1)
- **Statement:** RFC-0008 found two places where Utf8View text was not treated as text. While fixing them, four places in `sonarithm-data` turned out to read only some of the three string layouts (Utf8, LargeUtf8, Utf8View) that hold the same values:
  - **inference** (`infer/semantic.rs`): Utf8View was not classed as text; and both LargeUtf8 and Utf8View skipped the distinct-value count and the ordered-label re-encoding, so "low, medium, high" became ordinal only as Utf8;
  - **the data view** (`view.rs`): a dictionary of Utf8View values showed no text;
  - **provenance** (`provenance.rs`): a provenance column of Utf8View text, or a dictionary of it, was refused as invalid;
  - **transform expressions** (`transform/expr.rs`): only Utf8 text, or a dictionary of it, could be read.
  - **Why it matters:** in-memory data is normalised to plain strings (`read_batches`, F-100), but Arrow IPC and Parquet files keep the layout their writer chose (pyarrow's `large_string`, polars' string views), so the same data could compile differently depending on the library that wrote the file.
- **Fix:** one helper (`table::is_text`, `table::text_values`) that every reader uses. Tests in each module, and `crates/sonarithm/tests/string_layouts.rs`, which compiles the same table in each layout to the same Score.
- **Evidence:** the tests above; RFC-0008 §3 and §10
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 03 §2 and §3, RFC-0008, F-100
- **Papers:** none yet

### F-225 · Vitest 4's headless screenshots were scaled to 0.9375, so its baselines blended the 1px borders

- **Date:** 2026-11-26 · **Phase:** maintenance (B02-T03 code) · **Type:** engineering (test tooling) · **Status:** new
- **Statement:** With Vitest 5, all four `foundations` screenshot tests failed: each new screenshot was 1024 × 280 against a 960 × 263 baseline, which pixelmatch cannot compare.
  - **Why:** Vitest 4.1.12 fitted the tester iframe into Playwright's default page, scaling it by `min(1, page width / 1024, page height / 768)`. The page is 720 px high, so the scale was 720 / 768 = 0.9375 = 960 / 1024. Vitest 5.0.5 scales the iframe only when `browser.ui` is on, so headless runs capture at 1 : 1.
  - **What changed:** only the scale. The surface colours match exactly in all four themes. Every colour found only in the new screenshots is a token value drawn at full strength. In high-contrast light, `--border` oklch(0.4 0 0) is #484848, where the old baseline had a lighter blend, #585858. The old baselines understated the borders' contrast.
  - **Not the cause:** `toMatchScreenshot`'s defaults are the same in both versions (pixelmatch, threshold 0.1, timeout 5000 ms, `scale: "device"`). "Matcher did not succeed in time" is `expect.element`'s retry giving up on a size mismatch that could never pass.
- **Fix:** the new baselines are the screenshots the CI image (`playwright:v1.65.1-noble`, Vitest 5.0.5) captured in the failing run, from its `visual-baselines` artifact. They were not rendered on Windows.
- **Evidence:** CI job 139554179659 and its `visual-baselines` artifact. `@vitest/browser` 4.1.12 `orchestrator` `setIframeViewport` against 5.0.5's orchestrator, which applies the scale under `config.browser.ui`. Both versions' `defaultOptions` in `dist/index.js`.
- **Evidence level / confidence:** EV-C / Strong (sizes, colours and the source of both versions checked)
- **Affects:** testing-strategy §12 (visual baselines); `packages/ui/test/visual`
- **Papers:** none yet

- **Papers:** none yet

### F-226 · Playwright 1.65's Firefox crashes when axe runs after a named lookup, so two Preferences tests skip their axe scan in Firefox

- **Date:** 2026-11-26 · **Phase:** maintenance (B01-T08, B04-T04 tests) · **Type:** engineering (test tooling) · **Status:** resolved with Playwright 1.66.1 (#548, 2026-12-27)
- **Statement:** With `@playwright/test` 1.65.1 and its CI image, two E2E tests failed in Firefox only, with "frame.evaluate: Page crashed" in the final axe scan: `fr_118_preferences_choose_the_device_and_set_the_volume_by_keyboard` and `b04_t04_preferences_store_the_measured_latency_of_the_selected_device`.
  - **Steps before the scan:** every step before the scan passed, in Firefox too.
  - **Other browsers:** Chromium and WebKit passed.
  - **On 1.64.1:** main's last two runs, on the 1.64.1 image, passed both tests in Firefox.
  - **@axe-core/playwright:** 4.14.0 on both.
- **Cause (upstream):** microsoft/playwright#43967, a duplicate of #44135 and Mozilla bug 2090055.
  - **What crashes:** Playwright 1.65's Firefox (build 1572) crashes the content process when an element's `ariaLabelledByElements` is read both in Playwright's isolated world and in the page.
  - **How the tests hit it:** a named `getByRole` lookup does the first read and axe-core's scan does the second. Both tests make named lookups among the dialog's labelled controls before the scan.
  - **Fix status:** fixed by Firefox build 1575 and later on Playwright's main branch. 1.65.1 (2026-11-13) is the latest release and still ships build 1572.
- **Not a cause:** SONARITHM's code. Page content cannot legitimately crash the browser, and the same page passes on 1.64.1.
- **Workaround (until 2026-12-27, see the third trigger):** in these two tests, Firefox skips only the axe scan (removal tracked by #487). The test records a `fixme` annotation naming the upstream issue, so the report shows it. All the other steps still run in Firefox, and Chromium and WebKit still run the scan. Remove the skip when a Playwright release ships Firefox build 1575 or later.
- **Second trigger (2026-12-25):** `kb_01_every_registered_command_runs_from_the_palette` crashed the same way on #528 (CI job 149177199601), with no axe scan, in `locator.allTextContents`.
  - **Why:** in Playwright 1.65.1's source, `allTextContents` and `evaluateAll` resolve the whole locator in the page's world, including the palette's named `getByRole`. `count`, `textContent` and `getAttribute` resolve it in Playwright's own world.
  - **Fix:** the test reads one element at a time with those three. It needs no Firefox skip. Not yet confirmed in Firefox: that needs the next CI run.
  - **Upgrade:** 1.65.2 (2026-12-01) lists only dependency bumps, so it does not lift #487.
- **Third trigger (2026-12-27):** `keyboard_4_2_a_date_is_typed_to_go_to_it` crashed on #546 in all four finished Firefox runs (CI jobs 160718704228, 160730249556, 160742128516 and 160754921790), in its axe scan.
  - **Which read:** traced in Chromium and WebKit, where the property can be watched. At that scan axe reads `ariaLabelledByElements` of one element only, the dialog's Date field, which the test had looked up by its name. In the scan of `a11y_26_the_toolbar_zooms_and_pans_without_a_drag`, which passes, axe reads it of the "Open data" section only, which that test never looks up.
  - **Fix without a skip:** in Firefox, `seriousViolations` hides the property from the page's scripts during the scan, so axe takes the labels from the `aria-labelledby` attribute, as its own fallback does. In Chromium and WebKit the scans of 75 checks gave the same results with and without the property (six in Chromium and three in WebKit only once the page had settled), and made-up pages with a missing, empty or dangling label failed both ways. A label set only by a script would be a false alarm; the app sets none. Confirmed in Firefox by CI run 51997216389 (#546, head bca41f9f): all four browser shards passed, without retries.
  - **Skips removed:** `expectNoSeriousViolations` and the Firefox skips in the spec, export, inspector and mode tests are gone, so Firefox runs every axe scan. The scans that were skipped have not run in Firefox yet: that needs the next CI run. The property was hidden until the tests ran on Playwright 1.66 (#487).
  - **Upgrade:** Playwright 1.66.0 (2026-12-10) ships Firefox build 1586 and 1.66.1 build 1589, so the exit condition of #487 is met by either.
  - **Workaround removed (2026-12-27):** with Playwright 1.66.1, `seriousViolations` no longer hides the property, and axe runs unchanged in all three browsers. Confirmed in Firefox by #548's CI (run 52065511721): 376 Firefox tests passed, among them the five that #487 lists, and no page crashed. #487 is closed. The tests of the second trigger still read one element at a time, because that costs nothing.
- **Not reproduced locally:** Firefox does not launch on the Windows development machine. The evidence is CI job 139572491722 (1.65.1) against jobs 139562988096 and 139517563060 (1.64.1), and the upstream reproductions.
- **Evidence level / confidence:** EV-C / Strong for the upstream match (same browser build, same axe-then-lookup trigger, same error). The crash's exact read inside axe was not traced in our tests.
- **Affects:** `apps/desktop/e2e/audio.spec.ts` and `function.spec.ts` (two tests each, through `expectNoSeriousViolations` in `e2e/axe.ts`; the function tests met it on #498, CI run 45773586383); any later E2E test that runs axe after a named lookup in Firefox until the upgrade
- **Papers:** none yet

### F-227 · The installed release app meets PB-09 on all three CI runners, with one 84 ms outlier on macOS

- **Date:** 2026-11-26 · **Phase:** A02 close-out (B01-T04 data) · **Type:** benchmark · **Status:** new
- **Statement:** The `desktop-nightly` workflow installs the release bundle on each runner and runs its smoke test. The test times 30 `view_get` round trips of a cached 1.2 MB M4 view (1,200,088 bytes), from request to `ArrayBuffer` (`pb09` in `smoke.json`). Two runs, Tauri 2.12.5, both within PB-09 (≤ 30 ms for 1 MB) at p95:

  | Runner, webview | 2026-11-25 (p50 / p95 / max) | 2026-11-26 (p50 / p95 / max) |
  |---|---|---|
  | CI-LNX, WebKitGTK 2.52.6 (Xvfb) | 4 / 8 / 9 ms | 4 / 7 / 10 ms |
  | CI-WIN, WebView2 157.0.4341.60 and 157.0.4341.46 | 9.9 / 10.7 / 11 ms | 14.3 / 14.7 / 14.8 ms |
  | CI-MAC, WKWebView 21624.5.1.11.3 | 7 / 18 / 19 ms | 4 / 10 / 84 ms |

- **Reading:**
  - This is the product's IPC path, not the A02 spike's, and it agrees with the spike's CI numbers (F-040). The worst p95 leaves 1.6 times headroom.
  - One macOS round trip took 84 ms. One sample in 30 is a maximum, not a p95, and the runners are shared virtual machines. It is worth watching on a real Mac, which F-041's App Nap question needs anyway.
  - These are CI runners, not reference hardware (R-22).
- **Evidence:** the `smoke.json` printed in the job logs of `desktop-nightly` runs [45721428975](https://github.com/DuhItzAniket/SONARITHM/actions/runs/45721428975) (`dac31c3b`) and [45741192836](https://github.com/DuhItzAniket/SONARITHM/actions/runs/45741192836) (`885ff7fa`), both on a pull request that changes only GitHub Actions versions ([#486](https://github.com/DuhItzAniket/SONARITHM/pull/486)); benchmarks-log row "B01 (B01-T04)"
- **Evidence level / confidence:** EV-C / Moderate. Measured twice, but on shared virtual machines
- **Affects:** PB-09; A02-T05; ADR-0002 Confirmation (1); B01-T04
- **Papers:** P07

### F-228 · A React Aria tab panel whose content loads on demand stays a Tab stop for a moment, and WebKit then drops the focus to the page

- **Date:** 2026-11-26 · **Phase:** B05-T03 · **Type:** engineering (accessibility, focus) · **Status:** new
- **Statement:** React Aria's `TabPanel` takes `tabindex="0"` while it holds nothing tabbable, and drops it when a mutation observer sees a tabbable child. The Spec tab's editor loads on demand (PB-07), so for a moment after it appears the panel is still a Tab stop.
  - **Chromium:** Tab from the tab list reached the editor in every run.
  - **WebKit (Playwright 1.65.1, Windows):** in about two of three runs, a Tab pressed right after the editor appeared focused the panel; the panel then lost its tabindex while focused, and the focus fell to `<body>`.
  - **Settling:** polled every 200 ms, the panel had no tabindex at the first poll.
- **Fix (test):** the E2E waits for the panel to lose its tabindex before pressing Tab. The app is unchanged; a person is unlikely to press Tab within that moment, but a screen reader's quick navigation could.
- **Open:** whether to keep the panel's tabindex in step with the lazy content (for example by giving the loading text a focusable role, or by making the editor part of the first render). To be checked with NVDA in the HP-07 walkthrough.
- **Evidence:** `apps/desktop/e2e/spec.spec.ts` (`openSpecTab`); `react-aria` 3.53.1 `useHasTabbableChild` (a mutation observer; its `attributeFilter` names `tabIndex`, and HTML attribute names are lower case, so a tabindex change alone may not trigger a re-check; not confirmed).
- **Evidence level / confidence:** EV-B / Moderate (reproduced in WebKit only; the cause is read from the source, not traced)
- **Affects:** any React Aria tab panel whose content is loaded on demand
- **Papers:** none yet

### F-229 · CodeMirror's styles go in a `<style>` element, which a CSP without `'unsafe-inline'` blocks unless it has the page's nonce

- **Date:** 2026-11-26 · **Phase:** B05-T03 · **Type:** engineering (security) · **Status:** new
- **Statement:** CodeMirror 6 mounts its base theme through `style-mod` 4.1.5. On a document (not a shadow root) it adds a `<style>` element to `<head>`; it uses constructable stylesheets only for shadow roots. The desktop CSP is `style-src 'self'` with no `'unsafe-inline'` (09 §4), so that element needs a nonce.
- **Route:** Tauri 2 replaces every `__TAURI_STYLE_NONCE__` in a served HTML page with a fresh random nonce and adds it to `style-src` (`tauri` 2.12.5 `manager::replace_csp_nonce`, tauri-utils `STYLE_NONCE_TOKEN`). `index.html` carries it on `<meta property="csp-nonce">`, and the editor passes it to `EditorView.cspNonce`. The CSP is not weakened.
- **Evidence:** `style-mod` `StyleSet` constructor; `tauri` 2.12.5 `src/manager/mod.rs`. Checked in the desktop app (debug build, WebView2, Windows, 2026-11-26) through the remote-debugging port: the meta's token was replaced by a nonce, CodeMirror's `<style>` carried it, the editor rendered styled (`.cm-editor` `display: flex`, gutters, line numbers, the error mark), and the console had no CSP report. A `<style>` added without the nonce was refused with "Applying inline style violates … style-src 'self' 'nonce-…'", so the policy was in force.
- **Evidence level / confidence:** EV-B / Strong on WebView2; WKWebView and WebKitGTK follow the same nonce route, unchecked locally
- **Later check (2026-11-28, #505):** the same way, CodeMirror's popups were opened under the real CSP: a diagnostic's hover tooltip, the search panel (Primary+F) and the completion popup (Primary+I) with its info tooltip were drawn and placed (the tooltips `position: fixed`, the panel sticky), and the console had no CSP message. The HP-07 walkthrough repeats these three on each platform.
- **Affects:** 09 §4; `apps/desktop/index.html`, `apps/desktop/src/spec/nonce.ts`
- **Papers:** none yet

### F-230 · React Aria's number field is a text box, so a unit spoken in words needs a spin button of our own

- **Date:** 2026-11-26 · **Phase:** B05-T02 · **Type:** engineering (accessibility) · **Status:** new
- **Statement:** `react-aria` 3.53.1's `useNumberField` gives its input the text box role with `aria-roledescription="Number field"` and no `aria-valuenow`, `aria-valuemin` or `aria-valuemax`. Adding `aria-valuetext` to it fails axe's `aria-allowed-attr`: the attribute is not allowed on a text box. So React Aria's number field cannot say a value with its unit in words ("1,400 hertz"), which keyboard §5.8 asks for, and its `Intl` formatting has no hertz anyway (F-171).
- **Fix:** `UnitNumberField` (`@sonarithm/ui`, #389) is a spin button built from React Aria's `useSpinButton` and `useField` hooks, as the Slider is from its slider hooks: `aria-valuetext` is the value with its unit in words, `aria-valuenow`, `aria-valuemin` and `aria-valuemax` carry the number and range, and the description repeats the range and any default. React Aria announces a changed value text while the field has the focus, so a typed "1.2 kHz" is heard as "1,200 hertz" once committed. An entry that is not a number in the unit stays as typed and is marked invalid, while the value (and so the value text) stays the last valid one.
- **Caveat:** `useSpinButton` is not re-exported from `react-aria`'s root; it comes from the package's `react-aria/private/spinbutton/useSpinButton` subpath. The catalogue pins `react-aria` exactly, and the story's keyboard test checks the role, value text and announcement, so an upgrade that changes the hook fails a test rather than the user. Whether an editable spin button reads well in each screen reader is for the HP-07 walkthrough (React Aria chose a text box partly for iOS VoiceOver, which is not a SONARITHM target).
- **Evidence:** the first version's axe failure and accessibility tree in Chromium; the `UnitNumberField` story; `react-aria` `useNumberField.mjs` and `useSpinButton.mjs`.
- **Evidence level / confidence:** EV-B / Strong for the roles and attributes; screen-reader behaviour unchecked
- **Affects:** keyboard-and-navigation §5.8; design-language §11 (NumberField); any field that says a unit
- **Papers:** none yet

### F-231 · With a million rows open, the app core holds 87 MB and the web view's processes the rest of a 727 MB working-set total

- **Date:** 2026-12-06 · **Phase:** B05-T07 · **Type:** engineering (performance, memory) · **Status:** measured on private memory (2026-12-28): under the budget on HW-01, not measured on reference-class hardware
- **Statement:** The first PB-10 run on HW-01 (release build, WebView2 158.0.4370.61; 1,000,000-row CSV open; a 300 s hold reading a zoomed 2,000-pixel view each second; the smoke checks before it, including PB-08's 1M-point WebGL2 scene) peaked at 86.9 MB resident for the host process, which holds the app core and the dataset, and at 727.0 MB for the host and all its descendant processes. PB-10 counts the whole application (12 §8, decided 2026-12-06), so the run is over the 500 MB budget by that reading.
- **Caveat:** On Windows each process's working set includes the shared pages it maps, and the total adds them per process, so pages shared between the WebView2 browser, GPU, utility and renderer processes are counted more than once: 727.0 MB is an upper bound on what the app costs the machine. Two-minute single-core fuzz runs ran alongside on the same machine; they are separate processes and not in the total. One run, not repeated.
- **Caveat added 2026-12-26:** the sampler started PowerShell from the app, so PowerShell was one of the "descendant processes". Three runs of the same query took 69 to 70 MB of private memory and 84 to 92 MB of working set. How much of it is in the 727.0 MB is unknown, because that report lists no processes. Without it the run is still over 500 MB. The sampler now leaves out the process it starts, by its process ID.
- **Decision (2026-12-06, coordinator under delegation):** PB-10 is judged on the sum of each process's private memory (private bytes on Windows, PSS on Linux), and the working-set total is reported beside it (12 §8). The sampler now reads both, and the private working set on Windows, from one CIM query, and the report lists the processes at the peak. Windows private bytes count committed private memory whether or not it is resident; the private working set is the resident part.
- **Measured on private memory (2026-12-28, release build of 2db0dea1, WebView2 159.0.4402.78):** the whole app peaked at 445.1 MB (median 374.9) with all checks, and at 396.1 MB (median 357.6) without the PB-08 scene; budget 500 MB. The working sets were 604.5 and 525.8 MB, so by the first run's way of counting both would still be over it. The host held 67 MB. The web view holds the rest: its GPU process about half of the total (median 203 MB, of it about 30 MB resident), the page 48 MB in the median. The peak is in the first minute, and the hold shows no growth. One run of each kind, with other programs open; 445.1 MB is above half of the budget, so 12 §8 asks for reference-class hardware before it is declared met.
- **Open:** reference-class hardware; the same run on WKWebView and WebKitGTK; and what the web view's GPU process holds besides the PB-08 scene, which was not looked into. The web view, not the app core, dominates the memory.
- **Evidence:** [the first run's report](benchmarks/b05-pb10/pb10-hw01-2026-12-06.json); the reports of 2026-12-28 with [all checks](benchmarks/b05-pb10/pb10-hw01-2026-12-28.json) and [without the dense plot](benchmarks/b05-pb10/pb10-hw01-2026-12-28-skip-dense.json), and their [worklog](../sdlc/worklog/2026-12-28-b05-t07-pb10-private-memory.md); `apps/desktop/src-tauri/src/memory.rs` (how it is sampled).
- **Evidence level / confidence:** EV-B / Moderate: one run, one machine, an upper-bound method for the total
- **Affects:** PB-10 (12 §8); the benchmarks log's desktop table; the v0.4.0 checklist
- **Papers:** none yet

### F-232 · A mock host with one diagnostic hid a layout that left the workspace no height with a real spec

- **Date:** 2026-12-26 · **Phase:** B05-T09 · **Type:** engineering (testing, accessibility) · **Status:** new
- **Statement:** On the real desktop build (Windows, WebView2, 1280 by 801 CSS pixels) an ordinary spec with one track gets some twenty `SNR-SPEC-080` notes. With the Diagnostics tab open, the Status region grew with the list to 760 pixels, and the Project region, workspace and Inspector were left with no height. The browser tests did not see it, because the mock host's compile returned at most a few diagnostics. The same run showed that a warning only a compile finds was announced ("with 1 warning") but not listed: the live validation that runs when typing pauses had replaced the compile's list.
- **Fix:** the Status region is at most 40 % of the window and scrolls; a text that a compile has checked is not validated again. The mock can now return as many diagnostics as a real spec (`__SONARITHM_MOCK_COMPILE_NOTES__`).
- **Evidence:** `apps/desktop/e2e/frame.spec.ts` (`b05_t03_what_only_a_compile_finds_stays_listed_and_the_list_leaves_room`), which fails with either fix removed; the real-app run in [the worklog](../sdlc/worklog/2026-12-26-b05-t09-project-ui.md).
- **Evidence level / confidence:** EV-B / Strong for this build and window size
- **Affects:** `apps/desktop/src/e2e/`; testing-strategy (what the mock host can and cannot show)
- **Papers:** none yet

### F-233 · One "latest wins" rule for all polite announcements lost results and warnings, not only stale cursor moves

- **Date:** 2026-12-26 · **Phase:** B05-T09 · **Type:** accessibility · **Status:** new
- **Statement:** The live-region announcer replaced any polite text that had waited less than 50 ms. That is right for cursor moves (A11Y-17), but the app core and the UI each announce their own part of one action, often within that time. On the real build, "Spec applied … with 1 warning" replaced the app core's sentence that a track plays the mallet. The browser tests hid the loss: with it fixed, one expected only "New project" where "first.sonarithm saved." had been lost, and others expected exactly one of two texts.
- **Fix:** the announcer now follows the app core's queue policy (08 §4 "What waits"): only passing texts are replaced; messages that wait together are spoken as one text.
- **Evidence:** `apps/desktop/test/announcer.test.ts`; `apps/desktop/e2e/frame.spec.ts` (`a11y_17_a_warning_the_app_core_says_is_heard_with_the_result_that_follows`), which fails with the old rule.
- **Evidence level / confidence:** EV-B / Strong for what the live region is given; what screen readers speak of it is unchecked (HP-07)
- **Later (2026-12-26):** the native route now asks for every message to be delivered (ADR-0025 amendment), unchecked with a screen reader. In self-voicing a move still cuts off a status that is being spoken, by decision; the text stays in the history (08 §4).
- **Affects:** 08 §4; keyboard §9.1; B07 screen-reader checks
- **Papers:** none yet

### F-234 · "Speech off" silenced only half of the announcements, because each side muted its own and one side did not

- **Date:** 2026-12-26 · **Phase:** B05-T09 · **Type:** accessibility · **Status:** resolved
- **Statement:** keyboard §5.5 says that turning speech off stops SONARITHM sending announcements. The app core muted its own (B03-T09), but the UI's own, such as "Spec applied" and the palette's result count, were still given to the screen reader on both routes. The tests covered only announcements from the app core. It was found by reading the code for the self-voicing proposal. The same reading showed that the desktop app has no self-voicing at all, although a comment in `sonarithm-speech` says that the app enables it.
- **Fix:** the UI's announcer follows the app core's effective speech setting (08 §4 "Speech off"). Polite messages that report a failure are now marked as errors, so they are not lost with speech off.
- **Evidence:** `apps/desktop/e2e/announcer.spec.ts` (`b03_t09_speech_off_silences_the_uis_own_texts_on_the_*_route`), which failed on both routes before the fix; `apps/desktop/test/toggles.test.ts`.
- **Evidence level / confidence:** EV-B / Strong for what the announcer is given; not checked with a screen reader (HP-07)
- **Affects:** 08 §4; keyboard §5.5; OD-30; B07-T11
- **Papers:** none yet

### F-235 · Saving one preference undid others, because the dialog saved the copy of all settings it had read when it opened

- **Date:** 2026-12-26 · **Phase:** B05-T09 (B01-T08, B03-T09 and B03-T10 code) · **Type:** accessibility · **Status:** resolved
- **Statement:** `settings_set` replaces every setting. Every control of Preferences sent the copy read when the dialog opened, with its own change. Braille turned on in the same dialog, which goes through `modality_toggle`, was therefore turned off again by the next change of the volume, and the switch still showed it as on. Shift+B read the settings first, but a toggle pressed while it waited was undone too. No test changed two settings in one dialog.
- **Fix:** one function in the UI writes the settings: it reads them, changes one value and saves, and the UI's commands that change settings run one after another. The protocol did not change. This relies on the UI being the only client that writes settings; a second one would need a request that changes a single setting.
- **Evidence:** `apps/desktop/e2e/settings.spec.ts`: 12 tests, one for each saving control, the reported case and Shift+B; all failed before the fix. `apps/desktop/test/settings.test.ts` also checks that nothing else in the UI sends `settings_set`.
- **Evidence level / confidence:** EV-B / Strong for the UI with the mock host; not run in the real app
- **Affects:** 09 (Preferences); A11Y-10
- **Papers:** none yet

### F-236 · A run with a screen reader on the real window found UI faults that the browser tests had passed over, because none of them looked at size or at where the focus starts

- **Date:** 2026-12-26 · **Phase:** B05-T09 (B01-T07, B02-T05, B02-T06, B03-T09 and B05-T03 code too) · **Type:** accessibility · **Status:** resolved
- **Statement:** an agent worked through the project checklist with NVDA 2026.3.3 on a Windows build (9627a6ec), reading the speech as text. The project flow passed. Four faults were ours: (1) dialogs asked for up to 40 rem of content in a 32 rem box, so text and buttons such as Save and Relink were cut off sideways at every window size; (2) the start focus landed on the splitter at the edge of the Project region, taken for the region's first control; (3) a long line in the spec editor widened the whole Workspace, whose scrolling took the tabs out of view; (4) dialogs without an `autoFocus` put the focus on the dialog itself, so arrow keys read text instead of changing the choice.
- **Fix:** a dialog is as wide as its content asks for up to the window, and long names break; the splitter is never a region's first control; only the editor scrolls in the Spec tab; every dialog with a control to use starts on it. The keyboard reference, which is only read, still starts at its top.
- **Evidence:** `apps/desktop/e2e/dialogs.spec.ts` opens 24 dialogs and checks each at five window sizes down to 320 CSS px, at three sizes with the text at 200 %, and for its first focus; `workspace.spec.ts` (`b01_t07_the_start_focus_is_the_project_region_not_its_splitter`); `spec.spec.ts` (`b05_t03_a_long_spec_scrolls_only_the_editor_*`). In Chromium before the fixes, 17 of the 24 dialogs were cut off and 12 had no focused control; the other tests failed too. A test of the recovery offer had expected the start focus on the splitter, so it had kept the fault in place.
- **Evidence level / confidence:** EV-B / Strong for layout and focus in Chromium and WebKit; the fixes have not been heard with NVDA yet
- **Affects:** A11Y-25; KB-05; 09 "Focus on start"; design-language §11 (Dialog)
- **Papers:** none yet

### F-237 · NVDA reads an alert dialog twice, and one stray toolbar button after a dialog closes, by its own rules

- **Date:** 2026-12-26 · **Phase:** B05-T09 · **Type:** accessibility · **Status:** recorded; no change on our side
- **Statement:** in the run of F-236, NVDA 2026.3.3 read each alert dialog as a dialog with its text and then again as a page, and after some dialogs closed it said "Back 5 seconds, button" or "Forward 5 seconds" before the right place. NVDA's source accounts for both. For an `alertdialog` it collects the dialog's text as a description, which it does not do for `dialog`; it also gives every web dialog a browse-mode document of its own and reads it out when a control that keeps browse mode, such as Cancel, gets the focus. When the focus goes back to the page, it first says the line its browse cursor is on, before the focused control. While a modal is open React Aria makes the rest of the page `inert`, so that cursor's place is out of date and points at the start of the page, where the transport is.
- **What our focus does:** a trace in Chromium shows the focus on the page itself for a moment after a dialog closes, 1 to about 50 ms, then on the right control, and never on a transport button. React Aria waits a frame because the page is `inert` until then.
- **Not done:** dropping the `alertdialog` role would remove one reading and also what tells other screen readers that the question interrupts (APG Alert Dialog).
- **Not explained:** a single "R" said before "Resize Project, separator". No text in the page is "R", and only the two splitters' names begin with it. The start focus is no longer there.
- **Evidence:** NVDA source at tag release-2026.3.3: `NVDAObjects/IAccessible/ia2Web.py` (`findExtraOverlayClasses`), `NVDAObjects/behaviors.py` (`Dialog`, `WebDialog`), `browseMode.py` (`event_treeInterceptor_gainFocus`), `eventHandler.py` (`doPreGainFocus`); a focus trace of the app with the mock host
- **Evidence level / confidence:** EV-C / Moderate: read from the source and consistent with what was heard, not proved with NVDA's log
- **Affects:** HP-07; the known issues of v0.4.0
- **Papers:** none yet

### F-238 · Speech off did not reach a status text that a screen reader reads by itself, because it was a description and not an announcement

- **Date:** 2026-12-26 · **Phase:** B05-T09 (B05-T03 and B03-T09 code) · **Type:** accessibility · **Status:** resolved
- **Statement:** in a second run by an agent with NVDA 2026.3.3 (Windows build of 93411dec), the fixes of F-236 were heard to work, and speech off silenced the announcements. NVDA still read "Checking the spec." and "28 notes." after each edit in the spec editor. No announcement carries that text: it is the editor's `aria-describedby`, and NVDA reads the focused control's description again when it changes. Whatever a control is described by is therefore speech that no announcer setting controls.
- **Fix:** with speech off the line is no longer the editor's description, and an error that F8 or the Diagnostics tab goes to is said, which speech off had silenced too. Whether to say "1 error" while typing was decided against, INFER (OD-30; keyboard §5.9). The expression field of New function had the same fault, found by reading the code: its check now stays beside the field with speech off, until Open refuses the expression. The other controls were read through, and 08 §4 lists what changes on them and why it stays.
- **Evidence:** `apps/desktop/e2e/announcer.spec.ts` (`b03_t09_speech_off_silences_the_uis_own_texts_on_the_*_route`) and `function.spec.ts` (`b03_t09_with_speech_off_typing_an_expression_changes_nothing_a_screen_reader_reads`), which failed before the fixes; NVDA source at tag release-2026.3.3, `NVDAObjects/__init__.py`
- **Evidence level / confidence:** EV-B / Strong for what the page gives a screen reader; the fixes have not been heard with NVDA yet
- **Affects:** 08 §4; keyboard §5.5 and §5.9; OD-30; A11Y-17
- **Papers:** none yet

### F-239 · What the app core offered and no control reached: every layer passed its own tests, and the mock host hid the gap between them

- **Date:** 2026-12-26 · **Phase:** B05 (B01, B03, B06 and C03 code) · **Type:** engineering (test coverage) · **Status:** resolved but for profiles and presets (B05-T10)
- **Statement:** of the protocol's 86 commands, 18 have no sender in the desktop UI, and of its 14 events and the meter frames, 6 have no reader. 11 of the commands and 3 of the others leave a user without something that is built and tested in the app core: a quick spec for a data file or function, profiles and presets (SDR-15 and SDR-38, both MUST), live sound, the playback speed (FR-050), notices about the settings, notices about live windows, and the level meter. The rest are left out on purpose.
- **Why no test noticed:** the app core's tests send the command themselves. The UI's tests used hooks of the mock host that do what no user can: load a Score, start live monitoring. The mock also played and explored without a spec, which the app core refuses. One command had looked reachable in a text search, because the transport machine has a case for it that no control uses.
- **Also found, outside what the test covers:** no view lists the datasets a session holds or closes one, and a save includes them all; the `theme` setting is read by nothing; the playhead's clock is in a module that nothing imports, so the plot shows no playhead; `settings_notice` is sent at the start before the page listens, so a reader alone will not show it.
- **Fix:** `apps/desktop/test/reachability.test.ts` fails for a command without a sender or an event without a reader, and for a listed exception that is no longer needed. It reads the modules the app loads, not the mock host or the smoke run. It cannot see a control that covers only part of what a command is for, a setting without a control, or a sender in a function that nothing calls.
- **Closed since:** the first sound and the speed (#545); live sound, the notices about settings and live windows, and the list of open data (#546); the level meter and limiting (2026-12-27, #547, `src/transport/level.ts`): shown in the Status region and said on request.
- **Evidence:** that test, run with an entry taken out and with an entry too many (both fail); the other gaps were read in the code and not reproduced in the app
- **Evidence level / confidence:** EV-B / Strong for the lists; EV-C / Moderate for the other gaps
- **Affects:** FR-032, FR-044, FR-050; SDR-15, SDR-38; A11Y-12; testing-strategy §12; the notes of v0.4.0
- **Papers:** none yet

### F-240 · Fingerprint scheme 2 moved every fingerprint record once and raised every compiled Score to IR version 3, and changed no audio

- **Date:** 2026-11-26 · **Phase:** maintenance (A04 and B05 code) · **Type:** engineering (determinism, compatibility) · **Status:** recorded (RFC-0008)
- **Statement:** switching the data fingerprint to RFC-0008's value encoding (scheme 2), with the scheme named in every record, moved exactly the records it had to and nothing else.
  - **What moved:** the 2 pinned corpus digests; 16 insta snapshots (CLI 1, CURVASONA 1, NUMISONA 7, PLOTSONA 6, facade 1); 3 golden Scores and the parity Score; all 91 replication records (per record `data.fingerprint`, `manifestVersion` 2→3, `score.irVersion`→3, the added `data.fingerprintScheme` and the `releaseIndependentHash` that covers them: 455 lines); DS-001 to DS-005. In the Score snapshots the only changed lines are `data_fingerprint`, `ir_version`, the added `data_fingerprint_scheme` and one Score hash.
  - **What did not:** golden audio (every case identical at block 64 and 1024) and all 91 replication `output.sha256` values.
  - **IR version 3 everywhere:** under RFC-0007 §4 a Score records the lowest IR version that reads it. Every Score compiled from the data layer now names scheme 2, which needs IR version 3, so no compiled Score stays at 1 or 2, and tools from 0.1.0-alpha (IR version 2 readers) refuse them. This is the intended consequence; a Score whose header names scheme 1 keeps its form and hash.
  - **Dictionary order did not change one Score:** a spec with `timbre` on a text field compiled to the same tracks whether the field was a plain column or a dictionary that lists its values in another order. The fingerprints still differ, as RFC-0008 §3 requires, because other compile paths (NUMISONA's category order) can read the dictionary's order: scheme 2 is conservative there.
- **Evidence:** `crates/sonarithm-data/src/fingerprint/tests.rs` (layout and sensitivity property tests, the hand-built encoding); `crates/sonarithm/tests/fingerprint_scheme.rs` and `string_layouts.rs`; `crates/sonarithm-app/tests/projects.rs` (`rfc_0008_*`); `cargo xtask golden`; `cargo xtask replication --update`
- **Evidence level / confidence:** EV-C / Strong (every changed record diffed field by field)
- **Affects:** ADR-0013 (amendment 1), RFC-0002 §14, RFC-0007 §4, F-222, F-223, `datasets.md`; the P01 paper's method sentence
- **Papers:** P01 (the fingerprint's definition in the provenance paragraph)

### F-241 · An all-null dictionary column with no values panicked the scheme-2 fingerprint; arrow's `normalized_keys` asserts on an empty dictionary

- **Date:** 2026-11-26 · **Phase:** maintenance (A04 code) · **Type:** engineering (robustness, fuzzing) · **Status:** resolved in the scheme-2 encoder; the other call sites are issue #508
- **Statement:** the `columnar_read` fuzz target found a 2174-byte Arrow IPC file that `read_bytes` accepts but whose fingerprint panicked. Its `_snr_prov` column is `dictionary<uint8, utf8>` with every key null and no dictionary values. That is valid Arrow, but arrow-array 60.2's `AnyDictionaryArray::normalized_keys` asserts that the values are not empty. Scheme 1 hashed the IPC bytes and never resolved keys, so the panic came in with scheme 2 (F-240).
  - **The fix:** the encoder reads each key's index directly for its key type, both for whole columns and for dictionaries nested in other values. Valid data fingerprints exactly as before, because a valid key's index is the same number `normalized_keys` returned.
  - **Why the log showed no message:** the fuzz target installs an empty panic hook so that it can contain decoder panics (F-169). A panic outside the decoders therefore reached libFuzzer's entry point unexplained, as "non-unwinding panic". A plain test with no hook names the assert.
  - **The second input (#509's own run):** a 2131-byte Arrow IPC file (crash-59f32039…) with an `Interval(YearMonth)` column. The fingerprint refuses that type with `SNR-DATA-007` (RFC-0008 §3 gives intervals no encoding), and the fuzz check's `expect` turned that refusal into a panic. The library was right and the check was too strict: the check now accepts that one refusal, provided the table still round-trips and the re-read table is refused the same way. A file like this used to load, but a project holding it could not be saved, and a Score compiled from it recorded a zero data fingerprint without warning, which broke provenance and replication (rule 7, ADR-0013). #511 fixed both: the readers now drop such columns with an `SNR-DATA-016` warning, the compiler stops instead of writing a zero digest, and the fuzz check is strict again.
  - **The same trap elsewhere:** F-071 met this assert in `table.rs` and added `dictionary_indices`. NUMISONA, AUDAXIS and `view.rs` still call `normalized_keys`. Issue #508 moves them onto one helper and adds a disallowed-methods entry.
- **Evidence:** `crates/sonarithm-data/fuzz/corpus/columnar_read/seed-check-empty-dictionary` (the CI artifact, SHA-1 b0c0f1cd…) and `seed-check-interval-column` (SHA-1 59f32039…); `crates/sonarithm-data/tests/fuzz_regressions.rs` (`columnar_check_seeds_*`); `crates/sonarithm-data/src/fingerprint/tests.rs` (`an_empty_dictionary_fingerprints_without_panicking`)
- **Evidence level / confidence:** EV-C / Strong (the crash input reproduced and then passed)
- **Affects:** RFC-0008 §3 (no change to the encoding), F-071, F-169, F-240
- **Papers:** none

### F-250 · The cividis paper and its 256-entry table are CC0, not CC BY 4.0, and matplotlib's cividis differs from the paper's table

- **Date:** 2026-11-28 · **Phase:** maintenance (OD-29, for B04-T02) · **Type:** licensing · **Status:** recorded (OD-29 closed)
- **Statement:** OD-29 assumed the cividis paper (Nuñez, Anderton and Renslow, *PLOS ONE* 13(8): e0199239, 2018, [doi:10.1371/journal.pone.0199239](https://doi.org/10.1371/journal.pone.0199239)) was CC BY 4.0. Its article page says it is made available under the CC0 public domain dedication, "free of all copyright". The table OD-29 hoped for is there: supporting information S2 File, "Cividis" ([doi:10.1371/journal.pone.0199239.s002](https://doi.org/10.1371/journal.pone.0199239.s002)), a text file with a `% Continuous` header and 256 rows of sRGB values to 4 decimals, from `0.0000 0.1262 0.3015` to `1.0000 0.9169 0.2731` (SHA-256 `b7f72c98272a2378d7716f8b88622989baefe192286cad435d668231aff5fd4d` as downloaded on 2026-11-28).
  - **The other copies:** the authors' repository [pnnl/cmaputil](https://github.com/pnnl/cmaputil) holds exactly the same values in `colormaps/cividis.txt` (compared row by row), under a BSD-style licence (© 2017 Battelle Memorial Institute) that names no SPDX identifier. matplotlib's `_cividis_data` (`lib/matplotlib/_cm_listed.py`) is under the matplotlib licence (PSF-style, not on the allowlist), carries no credit, and **is not the paper's table**: per channel it differs by 3.7/255 on average and by up to 23/255, and its last entry is (254, 232, 56) against S2's (255, 234, 70). d3-scale-chromatic (ISC) has a fifth-degree polynomial fit, not a table. BIDS/colormap (CC0) has no cividis.
  - **Re-derivation:** the paper's Methods give the algorithm: viridis, Machado et al. (2009) deuteranomaly at severity 100 through `colorspacious`, CAM02-UCS, equal arc-length resampling of the a′–b′ path, and J′ linearised within the sRGB gamut. Library versions would move the result, so the published table is the better source.
- **Reading:** cividis can ship from S2 under the same licence as viridis and magma (CC0), with credit to the authors, and needs no change to the licence allowlists. Whether the article-level CC0 covers the S2 file, which carries no notice of its own, is TODO(verify). PLOS's [licences page](https://journals.plos.org/plosone/s/licenses-and-copyright) speaks only of "articles and other works we publish", and its supporting-information page states no licence (both checked 2026-11-28).
- **Evidence:** the PLOS ONE article page and its S2 file; `pnnl/cmaputil` `LICENSE` and `colormaps/cividis.txt`; matplotlib `LICENSE/LICENSE` and `lib/matplotlib/_cm_listed.py` (main, 2026-11-28); d3-scale-chromatic `src/sequential-multi/cividis.js` and `LICENSE`. The tables were compared in 0–255 units.
- **Evidence level / confidence:** EV-B / Strong for the licences (primary sources); Moderate for the CC0 scope of S2
- **Affects:** OD-29; design-language §6; supply-chain-and-licensing (colormaps); `packages/viz/src/colormaps.ts`; B04-T02
- **Papers:** none

### F-251 · glib 0.18's unsound `VariantStrIter` has no fix reachable from Tauri 2 on Linux, and nothing in the tree calls it

- **Date:** 2026-11-28 · **Phase:** maintenance (Dependabot alerts 1 and 3) · **Type:** engineering (supply chain) · **Status:** alerts dismissed as tolerable risk (coordinator, 2026-11-28); tracked in [#514](https://github.com/DuhItzAniket/SONARITHM/issues/514)
- **Statement:** GHSA-wrw7-89jp-8q8g (glib ≥ 0.15, < 0.20: unsound `Iterator` and `DoubleEndedIterator` impls of `glib::VariantStrIter`) matches glib 0.18.5 in `Cargo.lock` and in the A02 spike's lock. `cargo tree -i glib --target all` shows that only the Linux GTK stack pulls it in: tauri 2.12.7, wry 0.57.1, tao 0.37.2, muda 0.20.0 and webkit2gtk 2.0.2 all go through gtk 0.18.2, the last gtk3-rs release, which pins glib 0.18. No compatible bump exists. The only way in is `glib::Variant::array_iter_str`. A search of every crate in the tree that depends on glib (atk, cairo-rs, gdk, gdk-pixbuf, gdkx11, gio, gtk, javascriptcore-rs, muda, pango, soup3, tao, tauri, tauri-runtime, tauri-runtime-wry, webkit2gtk, wry) finds no call to it, and SONARITHM's code never uses glib.
- **Reading:** this is tolerable until Tauri moves its Linux backend to GTK 4, or a crate in the tree starts calling `array_iter_str` (#514 holds the grep to re-run on every Tauri, wry, tao or muda bump). The spike's lock cannot be retired yet: the Narrator, Orca and VoiceOver walkthroughs (HP-01 to HP-03) still build `spikes/tauri-webview`.
- **Evidence:** `cargo tree -i glib@0.18.5 --target all -e normal`; a grep for `array_iter_str` and `VariantStrIter` in the registry sources of the crates above (2026-11-28); Dependabot alerts 1 and 3
- **Evidence level / confidence:** EV-C / Strong for the current lock; re-check on every Tauri bump
- **Affects:** `Cargo.lock`, `spikes/tauri-webview/src-tauri/Cargo.lock`; supply-chain-and-licensing
- **Papers:** none

### F-243 · A PDF font's widths could overflow `u32` from one huge CID, and a repeated range could keep the reader busy for billions of steps

- **Date:** 2026-11-28 · **Phase:** C01 code (maintenance) · **Type:** engineering (robustness, fuzzing) · **Status:** resolved
- **Statement:** the `pdf_chart` fuzz target, which gates CI since #510, found that the vector-PDF reader trusted three things a PDF's fonts say:
  - **The CID overflow (the crash):** a CID font's `/W` array `c [w1 w2 …]` with a huge first CID `c`. `c` was saturated to `u32::MAX`, and `c + k` overflowed: a debug panic (`attempt to add with overflow`, `pdf/content.rs`), and a silent wrap in a release build.
  - **The `/Widths` case:** a simple font's `/Widths` with a huge `/FirstChar` had the same pattern (`FirstChar + i`).
  - **The repeated-range DoS:** a `/W` range `c_first c_last w` was capped at 65 536 codes per range, and so was a `ToUnicode` `bfrange`. But a file could repeat the same full range thousands of times, so one font could take billions of map inserts. That is a CPU denial of service, not a panic, and the fuzzer had not reached it.
- **The fix:**
  - **CIDs and character codes** past 65 535 (CIDs are 16-bit) are ignored, and the additions are `checked_add`.
  - **A step budget:** every `/W` and `ToUnicode` parse may write at most 2^20 entries, counting repeats, which is far above any real font.
  - **The rest of `pdf/` was scanned for the same pattern:** object streams use `saturating_add` and clamp counts to the data length, a stream's `Length` uses `checked_add`, ASCII85 uses `checked_mul` and `checked_add`, and octal escapes have at most three digits.
- **Evidence:** the CI crash input (4437 bytes, SHA-1 500dcd70…), committed as `crates/engines/sonarithm-plotsona/fuzz/corpus/pdf_chart/seed-regression-cid-widths-overflow`; `tests/fuzz_regressions.rs` (no panic hook, every `seed-regression-*` PDF through the fuzz target's check); `pdf/content.rs` tests `cid_widths_never_overflow_or_run_away` and `a_repeated_cmap_range_is_bounded`.
- **Evidence level / confidence:** EV-C / Strong (the crash input reproduced, then passed)
- **Affects:** C01-T08 (the PDF tier), #510
- **Papers:** none

### F-242 · Thin, one-colour axis groups removed 12 axis misreads in the raster corpus and changed no clean line or bar score; area fills are still not read

- **Date:** 2026-11-28 · **Phase:** C02 (maintenance, #516) · **Type:** engineering (accuracy) · **Status:** recorded
- **Statement:** `find_axes` accepted any group of adjacent long dark lines as an axis, so an area chart's fill, or a column of dark bars, passed for one. Accepting only thin groups (at most 4 lines, or 1 % of the image) of one colour (a mean colour within 40 per channel) removes those misreads without moving any clean score.
  - **The axes, before and after,** on all 36 DS-007 corpus PNGs:
    - vl-area@1x and @2x read the fill as both axes and the plot area as `[419, 33]` to `[799, 283]` (and its 2x double); now they find no axes.
    - vl-bar (4 renders) and plotly-bar (4 renders) read a bar as the y axis; now they find none.
    - d3-bar and d3-line at 1.5x moved their axes by half a pixel (826 to 826.5, 106 to 105.5), because the colour rule splits off an anti-aliased edge row.
    - The other 22 images are unchanged.
  - **Accuracy, with the C02-T08 harness,** which now also scores area charts (reported, not held to the bar):
    - every clean line and bar render scores exactly as before, and both runs meet the C02 bar;
    - JPEG renders, which are reported only, mostly improved: d3-bar's points went from 1–2 to 5–9 per render (RMS-F1 from about 0.29–0.33 to 0.71–0.999), and d3-line@1x at q90 has the right class again. `d3-bar@1.5x` at q90 now finds 8 points but with a median error of 47 %.
  - **What remains:** the area charts read 1 point before and after, at all variants except JPEG q60. The raster extractor does not read area fills yet, so area charts stay "reported" in the harness. That is a gap for the extractor, not for `find_axes`.
- **Evidence:** `crates/engines/sonarithm-plotsona/src/raster.rs` (`outer_line`, `max_axis_thickness`, `SAME_COLOUR`), `raster/tests.rs` (`a_filled_area_is_not_read_as_axes`), `accuracy/raster.rs` (`REPORTED`); the before and after runs used the same harness, with only `raster.rs` swapped (#516's parent commit against the fix), at 2026-11-28 on Windows.
- **Evidence level / confidence:** EV-C / Strong (all 36 corpus images and every variant measured both ways)
- **Affects:** C02-T02, C02-T08, #516, #518 (the spec path's fallback order is measured next)
- **Papers:** none

### F-244 · On the DS-007 raster corpus, reading the anchors' box before the detected plot area changes no score and moves no test record

- **Date:** 2026-12-06 · **Phase:** C02 (maintenance, #518) · **Type:** engineering (accuracy) · **Status:** resolved (closed by documentation)
- **Statement:** the spec path's area fallback order (#518): with no `plot_area`, the raster extractor reads the area the axis lines bound, else the box the anchors span. The app reads the anchors' box first since #517. The two orders were measured on the same corpus and give the same result:
  - **Accuracy:** the C02-T08 harness, run both ways (`measure_518_spec_path_area_order`, the anchors' box written into the calibration as its `plot_area`), gives two identical reports, line for line. That covers all 36 PNGs and every JPEG variant, held and reported.
  - **Records:** `plot_area` in `raster/extract.rs` was swapped by hand (the detected area skipped), and the whole workspace test suite run. All 1458 tests passed: no golden Score, snapshot or replication record moved.
  - **Why:** the corpus's hand calibrations put anchors on the outermost ticks, and the anchors' box is widened by half a category or 2 % of the span, so on these charts it covers the same marks as the axis lines' area.
  - **What it does not show:** a chart whose ticks stop well inside its axes, or anchors placed on inner ticks, would read differently. The corpus has none, so the order is a design choice here, not one the measurement settles.
- **Decision (coordinator, 2026-12-06):** the spec path is aligned only if a measurement favours it, and this one is neutral. So specs and the CLI keep the detected area first, the desktop app keeps the anchors' area, and both behaviours are documented: RFC-0005 "Reading in the app", [10 §C02-T03](../architecture/10-ingestion-and-extraction.md) and the CLI README. #518 is closed by documentation; revisit it if a corpus with anchors on inner ticks shows a difference.
- **Evidence:** `crates/engines/sonarithm-plotsona/src/accuracy/raster.rs` (`scores(anchors_first)`, the ignored measurement test); the hand swap of `plot_area` in `raster/extract.rs`, reverted after the run; 2026-12-06 on Windows, at feat/c02-t11-v2 on local/integration 4359795c.
- **Evidence level / confidence:** EV-C / Moderate (the whole corpus both ways, but the corpus has no chart where the two areas differ)
- **Affects:** #518, C02-T08, C02-T10
- **Papers:** none

### F-245 · React Aria gives the focus back to a tab or a row some milliseconds after its own restore, so a command that waits for it can still lose the focus

- **Date:** 2026-12-25 · **Phase:** B02 code (maintenance, #528) · **Type:** engineering (accessibility) · **Status:** resolved
- **Statement:** when a dialog closes, React Aria 3.53 restores the focus in the next animation frame, and only if it is still on the page's body. For an opener in a collection (a tab, a table or menu row), that restore only sets the collection's state; the element takes the focus later, in a React effect, without checking whether the focus has moved on. A palette command run in between has its focus taken back.
  - **First fix (f1d986d8):** it waited for the focus to return to the opener. It read the opener in a layout effect, which StrictMode runs twice in development. When React Aria is in its keyboard mode, the palette's field has the focus by the second run, so the "opener" was the palette's own field, and the wait ended at once.
  - **How it showed:** Playwright presses Enter for 0 ms, which kept Chromium and WebKit out of that mode. CI's Firefox failed. Holding Enter for 60 ms, as a person does, reproduced the failure in Chromium in every round after the first. Without StrictMode, as shipped, it did not occur.
  - **The fix:** the palette gives the focus back itself, in a microtask after its content unmounts, then runs the command. Both happen before any frame, so React Aria finds the focus off the body and restores nothing. Nothing waits.
- **Evidence:** `apps/desktop/src/commands/CommandPalette.tsx` (`RunWhenGone`); `e2e/palette-focus.spec.ts`, which now also holds Enter for 100 ms: 3 of 3 runs fail on the old code in Chromium, and 4 of 4 pass on the new code in Chromium and in WebKit; React Aria's `FocusScope`, `useSelectableCollection` and `useSelectableItem` sources.
- **Evidence level / confidence:** EV-C / Strong for the cause in Chromium. That CI's Firefox failed for the same reason is inferred, since Firefox does not start on this PC: the symptom, the code path and the failure on an early round agree. CI's next Firefox run is the check.
- **Affects:** B02-T07, #528
- **Papers:** none

### F-246 · The correction view could delete or correct another point than the one the person was on, because it took its target from a row number reported by the app core

- **Date:** 2026-12-26 · **Phase:** C02-T11 (maintenance, #528) · **Type:** engineering (defect; accessibility, data integrity) · **Status:** resolved on `next-batch`; on `main` since #528, in no release
- **Statement:** the Points tab kept no selection of its own. The form, the selected row and the edits all used the point on the row of the last `cursor` report. That row could be another point than the one the person had just heard, in four ways:
  - **A late focus (the flaky test).** The palette's "Points" focuses a row some frames later, or once the points have loaded. If the person had moved to another row by then, it took the focus, and the cursor, back to the first row.
  - **A report on its way.** Between focusing a row and the app core's report, Delete and Correct used the row before.
  - **A row returned to.** The table remembered only the last row it had sent itself. After the cursor had moved elsewhere, moving within that row, or back to it, sent nothing: the screen reader read one point and the form held another. This needs no race. "Next at this level" run from the palette on the Points tab, then an arrow key within the row, does it every time.
  - **Rows numbered anew.** The cursor is a row number. After Delete, then Undo from outside the table, the same number is the point that came back, not the one selected.
- **The fix:** the view holds its own selection, by point ID. A focused row or a clicked mark is the selection at once; a cursor move made elsewhere replaces it only if the app core numbered that move (`seq`) after it. Reports with no origin, which follow the data, select nothing. A selected point that is gone is not replaced: a press edits nothing and says why. A command that would focus a row late gives up once the focus has moved on.
- **Also:** the dataset table had the third fault, with no edit at stake: the cursor stayed on another row than the one being read. Both tables now share the code. Correcting it naively broke something else: a palette that closes focuses its row again, which would have pulled the cursor back between two runs of "Next at this level". A dialog giving the focus back is therefore not a cursor move.
- **Evidence:** `apps/desktop/e2e/points.spec.ts` and `cursor.spec.ts`, tests named `f246`: one per cause, with the mock host's replies or the page's frames held back, not repeated. All eight fail on the old code. The two flaky tests, 40 runs each in WebKit with one worker: 4 of 80 failed before, 0 of 80 after (another session had counted 7 of 80).
- **Lesson:** an edit should name its target by identity, from what the person was last told, never from a position reported back. The edit's guard (`was`, `SNR-APP-098`) could not catch this: the wrong point's value was read from the same wrong point.
- **Follow-up (2026-12-26, branch `c02-cursor-after-edit`):** the app core also kept the cursor's row number through a correction, so the readout and the explorer could stand on a neighbouring point. It now follows the point by its ID, or goes to the neighbour the Points tab chooses. Two more places counted rows from before the correction: the compiled Score, whose rows a correction does not renumber until the next compile (so a row was looked up as its neighbour, with the neighbour's cue), and the table and the plot, which did not read a corrected chart again. Tests named `f246` in `crates/sonarithm-app/tests/cursor.rs`, `app/points.rs` and `points.spec.ts`. The Rust was written without compiling it; its first build and test run are the batch's.
- **Then the compile (2026-12-26, same branch):** a correction did not compile, so Play gave the old value and nothing said so. The UI now compiles the applied spec again after a chart's corrections change (ADR-0017 "Chart points and edits"). Waiting for a burst of corrections to end brought a fault of its own: Play pressed within the wait would have started the old Score, and the compile would then have paused it. So Play runs the waiting compile first.
- **Then what a compile interrupts (2026-12-26, same branch):** a compile pauses playback and ends live monitoring, and nothing said why. A pause is now said, once per burst. During monitoring the compile waits until it stops, which is said once. A compile that waits can outlive its project: the app core reports the end of the monitoring before the UI hears that another project was opened, so nothing compiles between asking for a project and having it. A test with a slow reply fails without that guard.
- **Then what a dropped compile leaves behind (2026-12-26, branch `recompile-and-jump-keys`; found by the CURVASONA session in review):** opening another project drops the result of a compile that is running, but its report was still kept as the one to compare with. The first correction in the new project then repeated warnings the project had opened with. In the same way, a second project monitored live was never told that its corrections wait. Dropping a compile now drops all that was remembered of it. Unit tests named `f246` in `apps/desktop/test/recompile.test.ts` failed before.
- **Still open:** no control of the desktop UI starts live monitoring yet, so that rule is tested with the mock host only.
- **Evidence level / confidence:** EV-C / Strong: every cause is reproduced and fixed under a test. That the late focus caused the flaky failures is inferred from the match (always the first point) and from their absence after the fix.
- **Affects:** C02-T11, B04-T06, T-17; keyboard §5.6 and §5.12
- **Papers:** none

### F-247 · In WebKit, Primary+Home after Primary+End could leave the focus on row 1,000, because the browser scrolled the table back to an element that had become another row

- **Date:** 2026-12-26 · **Phase:** B04-T05 (maintenance) · **Type:** engineering (defect; accessibility) · **Status:** fixed (#543; the other keys and leaving the table in #545)
- **Statement:** the grid draws only the visible rows and reuses their elements. After Primary+Home loaded the first window, the focused element of row 1,000,000 showed row 1,000. The app scrolled to the top, and WebKit then scrolled back to the focused element. Row 1 was not drawn within the five frames the app waited, so the focus stayed on row 1,000, column 4, while the visible line and the announcement said "Rows 1 to 1,000". The person's next arrow key went on from there.
- **Cause:** the app had focused row 1,000,000 with a plain `focus()`, which leaves the scrolling to the browser. A trace found no script behind the scroll back. That WebKit does the focus's scroll late is inferred: with `preventScroll` on that one call the fault did not come in 80 runs, against 11 of 70 without it (same traced test).
- **A second fault, in every browser:** Primary+Home pressed while the last window was still loading was not taken as a jump, because the window shown was still the first. The last window then arrived and took the focus: the person asked for the first row last and got the last one. The other order had the same fault.
- **The fix:** the table scrolls the cell into view itself, at once; it scrolls again on each frame until the row is drawn; and a jump pressed during another starts from where that one is going. A window that was given up is neither shown nor said.
- **Evidence:** `apps/desktop/e2e/table.spec.ts`, two tests named `f247`: one takes the first scroll back as WebKit did, one holds the page back. Both fail every time on the old code, in Chromium and WebKit. The flaky test in WebKit, one worker: 3 of 40 failed before. After: 0 of 40, and 0 of 20 in Chromium.
- **Then the other keys (2026-12-26, branch `recompile-and-jump-keys`):** an arrow key pressed while a jump loaded still moved in the window shown, which was read, and then the jump landed and was read too. Now the arrows, Page Up, Page Down, Home and End start from the cell the jump goes to, as if it had landed at once. The focus lands once, on the last cell asked for, and one range is said. A third `f247` test counts every cell that takes the focus and every range said; it fails on the code before.
- **Then leaving (2026-12-26, branch `next-frontend`):** after Tab or F6 during a jump, the landing pulled the focus back into the table. With the command palette open the focus stayed, but the range was said, about a place the person was no longer in. The window still changes now, but a person who has left keeps the focus and hears nothing; one who is back before it lands gets the jump. The range is said when the cell has the focus, not before. A page that cannot be read leaves the person where they were, with the keys working; that was right already and now has a test. Nothing said that the page failed; since branch `table-read-failure` it is said once per press, with the row the person is still on. That work found three more silences: a sort that failed left its column marked as sorted, a dataset whose first page failed left the last dataset's rows under the new name, and its Try again would have asked for the last one's sort column.
- **Lesson:** a flaky focus test was a real fault again (F-246). In a list that reuses its elements, never leave the scroll of a focus to the browser.
- **Evidence level / confidence:** EV-C / Strong for the fault and the fix; Moderate for WebKit's part.
- **Affects:** B04-T05; keyboard §5.6
- **Papers:** none

### F-248 · With text at 200 %, the frame of the desktop app cuts off or covers controls, because only its regions scroll and its toolbars do not wrap

- **Date:** 2026-12-27 · **Phase:** B05 (B02-T06 code) · **Type:** engineering (accessibility, layout) · **Status:** fixed: the frame in the next batch (2026-12-27), the Inspector and the column headings on `breakpoints-follow-text`
- **Statement:** measured at 100 % and 200 % text, from 1280 px down to 320 px wide.
  - **Covered:** in a window of 640 × 480 px, the smallest the app allows, at 200 % text, the switch between Project, Workspace and Inspector lies wholly under the workspace. The top bar needs 243 px and gets 159, because the frame is as high as the window and lets the bar shrink. A mouse cannot reach the three buttons, and their focus is not seen. F6 still shows each region. The workspace is 48 px high then.
  - **Cut off, but reachable:** at 200 % text the transport toolbar is 1012 px wide, so in a window of 960 px or less its last controls are off the right edge. At 320 px the Status tabs are too: their row is 612 px wide. Both need scrolling sideways; focus brings a cut control into view. At 320 px and 100 % text, which is what 400 % zoom gives a 1280 px window, the toolbar is cut as well (513 px), which WCAG 1.4.10 does not allow.
  - At 100 % text and 640 px or more, nothing is cut or covered. **Corrected while repairing:** that measurement did not open the Points tab. There, a switch near the end was out of view when it took the focus, at 640 × 480 px and at 1280 × 800 px, and the page was higher than the window at all nine window sizes measured, up to 1920 × 1080 px.
- **The second defect, found by the new test:** the regions scroll, but nothing said that what is positioned inside them belongs to them. The hidden input of a switch, which holds the focus, was placed against the frame's middle part instead. It made the page 1197 px high in a window of 800, and Tab to "Include notes" scrolled the page by 397 px and showed neither the switch nor its focus. Dialogs had the same fault.
- **The third, found by a review of the repair:** a menu higher than the window did not scroll, so End put the focus on an item nobody could see.
- **Why no test noticed:** the frame's tests used 100 % text and no window lower than 600 px. The tests at 200 % text were about dialogs and the output level.
- **Repair:** the toolbars, the rows of tabs and the groups of toggle buttons wrap; the top bar does not shrink; the middle part keeps 8rem, and the page scrolls down when the window is too low for that. Each scrolling region and each dialog now holds what is positioned inside it, a menu scrolls, and a control that takes the focus is scrolled clear of the edge. Wrapping alone would make it worse: at 640 × 800 px and 200 % text, the top bar grows to 361 px and the workspace shrinks from 217 to 99 px.
- **Found by CI in Firefox (#552):** F6 went to the Project region with 28 % of it in view at 640 × 480 px and 200 % text, and 40 % at 320 px. Firefox does not scroll for a focus when part of the target is in view; Chromium and WebKit do, and the frame relied on it. It now brings its target into view itself. A test in which `focus()` never scrolls gives the same two numbers on the old code, in Chromium and WebKit.
- **Left over at first, with text at 200 %:** in a window of 960 px or more, the Inspector was 320 px wide and its fields needed 488, because the breakpoints and the side widths were in pixels and the fields grow with the text. A column heading that took two lines showed only the first ("temperature (°C)" lost its unit at 1280 px).
- **The second repair:** the breakpoints and the widths of the side regions grow with the root font size. The breakpoints alone would not do: at 150 % text and 1920 px, the layout is still Wide, and there the Inspector was cut off too. Each column of a table is now at least as wide as its heading, up to 16rem, and the table scrolls sideways where the columns do not fit.
- **Open:** a heading of more than about 30 characters still loses its end, at every text size.
- **Not known:** whether the text size of Windows reaches the page in WebView2. The text was enlarged by the page's root font size.
- **In the real app (B05, 2026-12-27, Windows debug build of 1a1e681a, text enlarged by the page's root font size):** the layout, the F6 round and the whole Inspector were right at 100, 150 and 200 % text, in seven combinations up to 1450 px. Wider ones did not fit the screen ([worklog](../sdlc/worklog/2026-12-27-real-app-batch-552.md)).
- **What changed at 100 % text:** every element and a picture of nine states at nine window sizes, before and after, in Chromium and WebKit. From 800 px wide nothing looks different. The polarity buttons of the Inspector needed care: they were 12 px wider than their section, 27 px where a scrollbar takes its place, and would have wrapped. At 640 × 480 px the transport takes two lines where it squeezed its labels, so the top bar is 22 px higher.
- **In the real app (B05, 2026-12-27, Windows debug build of 462ce430):** at 640 × 480 and 1280 × 800 px with text at 200 %, in five tabs, every control that was shown is seen whole, can be reached and shows its focus, and no bar scrolls sideways. The text was enlarged in the page, not with the text size of Windows. The sections of the Inspector were closed, so this says nothing about its fields.
- **Evidence:** before, a temporary Playwright test in Chromium on commit `611fdaa6`, which measured every control and looked at nine points of each with the focus on it. After, `apps/desktop/e2e/small-window.spec.ts`, which does the same in Chromium and WebKit at 640 × 480 px with 200 % text and at 320 × 256 px, and `apps/desktop/e2e/frame.spec.ts`; both fail on the old styles
- **Evidence level / confidence:** EV-C / Strong for the layout; none for how often it is met
- **Affects:** A11Y-05, A11Y-25; design-language §4.3 and §13; the notes of v0.4.0
- **Papers:** none

### F-249 · When the text or the window changed size, the focused control could be left out of view

- **Date:** 2026-12-27 · **Phase:** B05 (B02-T06 code) · **Type:** accessibility · **Status:** fixed
- **Statement:** with the focus on a control of a side region, larger text left the control focused but scrolled out of view (found by B05 on the mock page). It is not only the side regions and not only the text. In Chromium and WebKit alike, a button of Project, a field and a radio button of the Inspector, a field of the Points tab, a cell of the data table, the caret of the spec editor and the last button of Preferences were lost from view at 150 or 200 % text, or in a lower or smaller window.
- **Cause:** what is above the control grows, or its region gets lower, and every scroll position stays as it is. Neither the browser nor the app follows the focus. It is older than the breakpoints that follow the text.
- **Fix:** `apps/desktop/src/app/frame/focus-in-view.ts` knows whether the focused control was in view before a change and, if it was, scrolls to it afterwards, by as little as shows it. It follows the change for 20 frames, since the tables measure their rows after the frame has chosen its layout.
- **What it leaves alone:** a control that is still in view, one that the person had scrolled away from, and everything once the person scrolls, presses or types while the change is followed. A scroll by a tool, such as voice control, sends no wheel and no key; it is known by a scroll position that changes while no size does. `focusInView` of F-295 did not fit: it takes the focus again and switches the focus ring on, also for a person with a mouse.
- **The spec editor, looked at after B05 saw only part of it in the real app at 1280 × 800 px and 200 % text:** the caret and its line are in view there, for every way in (Chromium). The editor is 315 px high and its region has 256, so a part is always out of view. In WebKit there was a fault of its own, at every text size: when a long spec got the focus back, by Tab or F6, WebKit scrolled the text to its start, and the caret was out of view until a key was typed. The editor (`CodeEditor.tsx`) now shows its caret when it gets the focus other than by a press.
- **In the real app (B05, 2026-12-28, Windows debug build of 6435a720, nobody at the laptop):** the six checks that had failed on 1a1e681a pass: the focus stays in view in Project and in the Inspector as the text grows to 150 and 200 %, and the line of the caret in the spec editor at 1280 × 800 px and 200 % text ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)). The text was enlarged in the page.
- **Evidence:** `apps/desktop/e2e/focus-in-view.spec.ts`. Without the repair of the sizes, eight of its tests fail in both browsers; without that of the editor, two fail in WebKit. The guards against moving too much fail when their rule is taken out
- **Evidence level / confidence:** EV-C / Strong for Chromium and Playwright's WebKit
- **Not checked:** the text size of Windows, a screen magnifier, which follows the focus itself, and Firefox
- **Affects:** A11Y-05; WCAG 1.4.4, 1.4.10, 2.4.7, 2.4.11; design-language §4.3
- **Papers:** none

### F-270 · The spec editor lost typed letters when React was slower than the typing

- **Date:** 2026-12-25 · **Phase:** B05-T03 · **Type:** engineering (defect) · **Status:** fixed
- **Statement:** `CodeEditor` wrote its `value` back into the document whenever the two differed. Under load React hands back an older text after the next key was typed, so the editor replaced the newer document with the older one. The letters typed in between were lost, and so was the undo history, which a text from outside resets.
- **How it showed:** the `Completion` story failed once on #528 (CI job 160225170336, one theme of four): after typing `"n`, the document held `""`. The same job had passed before.
- **Reproduced:** a story whose parent hands each text back 40 ms late, typed at 5 ms a key, fails with the old editor and passes with the new one.
- **First fix (c930842a), replaced:** the editor remembered the texts it had reported and ignored one that came back. It guessed whose text it was by comparing, and a text can come from both sides. Typed and deleted within one React batch, a text never comes back, so it stayed on the list; when an undo or the inspector then set that same text, the editor took it for its own and went on showing the old one, with the session on another. The B05-T03 review found and reproduced this before the code was released.
- **Fix:** the owner says whose text it is. `CodeEditor` takes a `revision`, which the Spec tab raises only when it follows a change of the session, and the editor writes `value` to the document only then. Whatever else comes back is its own text, perhaps late, and is left alone.
- **Found with it:** text typed between Apply and the app core's answer was reported as "changed outside the editor", because the applied text came back to a draft that had moved on. The store now says which text the editor's own Apply set, and that text becomes the base.
- **Evidence:** the stories `TypingWhileBusy` and `OutsideTextOnceTyped` (the second fails on c930842a), and `b05_t03_typing_before_apply_is_answered_is_not_an_outside_change` in `apps/desktop/e2e/spec.spec.ts` (fails on c930842a).
- **Lesson:** a story that fails once in CI can be showing a real race. The earlier fix for this story (#505) made it wait for the typed text, which treated the symptom.
- **Evidence level / confidence:** EV-C / Strong for the race, which the story reproduces; the CI failure itself is matched by its symptom, not traced.
- **Affects:** `packages/ui/src/editor/CodeEditor.tsx`, and the Spec tab that uses it. No release has shipped the editor.
- **Papers:** none yet

### F-252 · Raising the workspace `rust-version` made cargo re-pick dependency edges among versions already locked

- **Date:** 2026-12-07 · **Phase:** maintenance (RUSTSEC-2026-0628, ADR-0034) · **Type:** engineering (supply chain, reproducibility) · **Status:** new
- **Statement:** with cargo 1.99, `cargo update -p pin-project-lite --precise 0.2.19` changed only pin-project-lite while the workspace declared `rust-version = "1.88"`. The same command after raising it to 1.89 also rewrote eight dependency edges between versions that were already in Cargo.lock: tempfile now takes getrandom 0.3.4 and windows-sys 0.52.0 (was 0.4.3 and 0.61.2); rustix, errno and winapi-util take windows-sys 0.52.0; dirs-sys and winreg take 0.59.0; bindgen and cssparser-macros take syn 3.0.10 (was 2.0.119). No package was added or removed by it, and every version picked is compatible with 1.89 (windows-sys 0.52/0.59/0.61 declare 1.56/1.60/1.71, getrandom 0.3.4/0.4.3 declare 1.63/1.85, both syn versions 1.71).
- **Reading:** edition 2024's MSRV-aware resolver re-resolves edges that more than one locked version satisfies whenever `rust-version` changes. The result is deterministic, and a `--locked` build needs it, so an MSRV change and its lockfile go in one commit. `cargo deny check` (advisories, bans, licences, sources) passed with it.
- **Evidence:** `fix/deny-calamine-pin-project` (5cca638f, rebased on 634ae95f); a structural diff of the two lockfiles (per-package dependency sets); the crates.io index's `rust_version` fields (2026-12-06)
- **Evidence level / confidence:** EV-C / Strong for what changed; Moderate for the cause (inferred from the before and after, not from cargo's source)
- **Affects:** ADR-0034; supply-chain-and-licensing (lockfile policy)
- **Papers:** none

### F-253 · A followed file could give wrong values: a half-written line was read from its middle, and an empty cell moved the values after it

- **Date:** 2026-12-26 · **Phase:** B06 (B06-T02's file tail and serial adapters) · **Type:** engineering (data integrity) · **Status:** fixed and tested
- **Statement:** two faults in `sonarithm-stream` changed values without any sign. (1) Following starts at the end of the file. If the file ended in half a line, such as `4,4` of `4,40`, the rest of that line was read as a row of its own: `v0 = 0`. (2) Empty cells were dropped before the columns were counted, so `1,,3` gave `v0 = 1`, `v1 = 3`, and the third column's value was heard and shown as the second's. A serial port had the second fault too.
- **Also found, without wrong values:** a line that is not UTF-8 made the reader reconnect at the same place for ever; a truncated file was not noticed, and its new lines were skipped after a reconnect; a line that could not be read was not counted; the header was never used, so columns were called `v0`, `v1`, …; and `v10` came before `v2`.
- **How it was found:** by reading the code, by Lane U (the names, the empty cell and the order) and by maintenance (the rest), while preparing "Listen live". The existing tests used whole lines without empty cells.
- **The fix:** a followed file starts at its last complete line, an empty cell between two delimiters is a missing value in its own column, and followed CSV files are read by the file importer's rules ([07](../architecture/07-engines.md)).
- **Evidence:** `crates/sonarithm-stream/tests/adapters.rs::f_253_a_line_half_written_at_the_start_is_read_whole`, `…::f_253_an_empty_cell_moves_no_other_value`; `src/decode.rs::f_253_an_empty_cell_keeps_its_place`, written before the fix
- **Evidence level / confidence:** EV-C / Strong (all three tests failed on the old code and passed with the fix, run by AXONOTE's lane on 2026-12-26)
- **Affects:** B06-T02, FR-005, AGENTS.md rule 7; any live sound from a followed file or a serial port

### F-254 · `1,234` in a file that is not separated by commas was read as 1234, although it is as likely 1.234

- **Date:** 2026-12-26 · **Phase:** A04 (A04-T02's CSV reader), B06 · **Type:** engineering (data integrity) · **Status:** fixed and tested
- **Statement:** without a declared decimal comma, a comma before exactly three digits is a thousands separator. In a file with semicolons, tabs or bars between the fields, the comma is often the decimal sign: spreadsheets write semicolons in countries that use a decimal comma. Such a value was then 1,000 times too large, with no diagnostic. A followed file had the same fault.
- **How it was found:** the coordinator asked, while followed CSV files were being given the importer's rules, whether the importer warns about it. It did not.
- **The fix:** in such a file, a column whose commas all have that form, with nothing in the column to settle it, stays text, with the warning `SNR-DATA-038`. `1,234,567`, `1,234.5` and `12.5` settle it. A numeric date that could be day-first or month-first already worked this way (`SNR-DATA-036`). Files separated by commas read as before.
- **Still open:** a file without a header, with two columns and a decimal comma in every row (`10:00;21,5`), splits into two fields at the comma as evenly as at the semicolon. The comma wins the tie, so the second column is read as 5 (`sniff_delimiter`). A header without a comma prevents it. Also, a project that was saved with such a file linked, by a version with this fix, opens without saying `SNR-DATA-038` again, so a person who receives it is not told why the column is text. The coordinator decided to leave that for v0.4.0.
- **Evidence:** `crates/sonarithm-data/src/source/csv.rs::f_254_a_comma_that_may_be_a_decimal_point_gives_no_number`, and the test of the same name in `src/source/csv/lines.rs`, written before the fix. Both fail on the old code (ab95cbb1) and pass with the fix (from 9e93bdfc on). The fuzz targets `csv_read` and `stream_line` found no crash (9e93bdfc). In the real app and on the command line (Windows, 9573900a, test files): the column stays text and the warning is said once; corrected numbers are read as 1.234; `decimalComma` gives 1.234 for `true` and 1234 for `false`; a project that an older build saved says why its linked file is unavailable
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** A04-T02, B06-T02, FR-001, AGENTS.md rule 7; any saved project that links such a file

### F-255 · The options of a `file` source were read from the spec and then never used

- **Date:** 2026-12-26 · **Phase:** A05 (the compiler's `file` source) · **Type:** engineering (integration gap) · **Status:** fixed and tested for CSV and TSV; open for the other formats and for `sheet`
- **Statement:** a spec may give `data.source.options` (04 §3), and four messages tell the user to set one there (`decimalComma`, `dateFormat`, `header`, `encoding`). The compiler took `path` and `format` from the source and read every file with the default options, so the advice had no effect and a misspelt option was not reported. The tests of these options call the data layer directly.
- **How it was found:** by checking that a person can act on the new `SNR-DATA-038`.
- **The fix:** the compiler gives the options to the CSV reader. An option it does not know is an error (`SNR-DATA-006`) at `/data/source/options`.
- **Still open:** `sheet`, and the options of JSON and spreadsheet sources, are ignored in the same way. A spec that names a worksheet plays the first one with data; only the information message `SNR-DATA-022` names the sheet that was read.
- **Evidence:** `crates/sonarithm-compiler/tests/data.rs::f_255_the_options_of_a_csv_source_are_used`, written before the fix, fails on the old code (ab95cbb1) and passes with the fix (from 9e93bdfc on); `crates/sonarithm-compiler/src/data.rs::FileSource`. The command line of 9573900a uses `decimalComma` from a spec (Windows)
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** A05, FR-001; every message that names a source option

### F-256 · A CSV or spreadsheet without a header lost its first row when that row had a decimal above whole numbers

- **Date:** 2026-12-26 · **Phase:** A04 (A04-T02's header detection), B06 · **Type:** engineering (data integrity) · **Status:** fixed and tested
- **Statement:** a first row counts as a header when one of its values does not fit the type of the column below it. A column of `4` and `5` is one of whole numbers, and `3.5` did not fit those. So `2026-12-26,ok,3.5` above `2026-12-27,ok,4` became the column names "2026-12-26", "ok" and "3.5". The first row was not data any more, and only the information message about the file's format said "first row is the header".
- **How it was found:** AXONOTE's lane ran the tests of followed CSV files for the first time. A followed file learns its columns from as few as two lines, where this is likely. An opened file needs whole numbers in all of the first 100 rows below.
- **The fix:** above whole numbers, any number is data. That already held for `1,2,3` above decimals.
- **The other way round:** a header of decimals above whole numbers, such as `site,0.5,1.5` above `a,1,2`, is now read as data, as `site,1,2` was before. Nothing in the file tells the two apart; the CSV and spreadsheet option `header` does.
- **Reach:** none of the 81 CSV and TSV files in the repository has such a first row. A saved project that links one opens with that data unavailable, because its table differs.
- **Evidence:** `crates/sonarithm-data/src/source/csv/lines.rs::numbers_without_a_header_are_data_at_once`, which failed before the fix; `src/source/csv.rs::f_256_a_first_row_with_a_decimal_above_whole_numbers_is_data` for opened files, which passes
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** A04-T02, B06-T02, FR-001, AGENTS.md rule 7

### F-257 · lychee asks a site that is down again for every place that cites it, one after another, so one dead site can hold the link check for longer than its time limit

- **Date:** 2026-12-26 · **Phase:** maintenance (docs CI) · **Type:** engineering (CI) · **Status:** fixed (#546); the new check ran on the pull request and on main and passed, each time in under two minutes
- **Statement:** In the 25 latest `docs.yml` runs before the change, `docs / external-links` ended by itself 16 times, 15 of them within 5 minutes, and was stopped at its 15-minute limit 8 times, without any output; one was still queued. lychee 0.24.2 remembers a link that answered but not one that timed out, and it lets only one request at a time through for one address. So each place that cites a dead link waits for all of its attempts in turn. On a local server that never answers, 8 files citing one address took 32 requests and 64 s with a 2 s timeout and 3 retries.
- **What fits it:** The run of 2026-12-11 took 720.6 s, and its only link that timed out in several places was cited 6 times: 6 × 4 attempts × 30 s = 720 s. The documentation cites `sonification.de` in 59 places, one page of it in 50. When that site refuses connections (10 s per attempt), that page alone needs 50 × 4 × 10 s, over half an hour. It did not answer from HW-01 on 2026-12-26.
- **A second way to stall:** lychee doubles a pause of up to 30 s for a site on every 429 answer, and our policy accepts 429, so nothing shows it. On the local server, 60 links that all answered 429 were not done after 100 s. The documentation has 333 different github.com links, so GitHub's limit could do this too. No 429 from GitHub was seen from HW-01.
- **Not known:** which site held the stopped runs. lychee prints nothing before its end, so their logs do not say. Other runs passed while two of them hung, so it depends on the runner too.
- **The fix:** `external_links.py` gives lychee each address once (988 instead of 2,030), with one retry and 15 s per attempt, and stops it after 8 minutes. The report names the sites that had not answered, the sites that answered 429, and each place that cites a failed link.
- **Measured:** 71 s for all 988 links with lychee alone and 109 s with the script (HW-01, home connection, 2026-12-26), with `sonification.de` not answering in the first run.
- **Evidence:** the job logs of runs 48700406932 (720.6 s) and 51936182910 (stopped); lychee 0.24.2's `host.rs`, `cache.rs` and `website.rs`; `.github/scripts/external_links.py` and its tests
- **Evidence level / confidence:** EV-C / Strong for how lychee waits (read in its source and reproduced); Moderate that this is what stopped the CI runs
- **Affects:** `docs.yml`, `lychee.toml`, ci-cd

### F-258 · The audification calculator shows an error for data whose rows are more than about two minutes apart

- **Date:** 2026-12-27 · **Phase:** maintenance (affects C03-T05, C03-T08) · **Type:** engineering (audification, usability) · **Status:** fixed (the message, and the limit by RFC-0007 amendment 4)
- **Statement:** without a chosen speed-up, the app core takes the one that puts the top of the band at 4 kHz (SDR-44). It then refuses it when it is above 1,000,000 (RFC-0007 amendment 3). For a time field with dates the rate is in rows per second, so the limit is reached when the rows are more than 125 seconds apart: hourly and daily data always reach it. The calculator in the Inspector then shows "The speed-up k = … is outside 0.001 to 1000000" for a speed-up that nobody chose.
- **How it was found:** in B05's run in the real app (462ce430), on a file of 60 rows a minute apart but for the last, which has the date 9999-12-31. That makes the rows about 135 years apart on average, and k was 34,120,010,196,474.58. The same follows for ordinary hourly or daily data from the code (`choose_k`, `K_MAX` in `sonarithm-curvasona`); it was tried later the same day, see below.
- **What it means:** a track with the `audify` mark and no `k` is refused in the same way, with the same code (`SNR-ENG-463`). A smaller k does not help much: at the limit, daily data reach 5.8 Hz, which nobody hears, and hourly data 139 Hz.
- **Tried with files** (app core, 2026-12-27): rows 2 minutes apart work (k = 960,000); 3 minutes (1,440,000), hourly (28,800,000) and daily rows (691,200,000) were refused. Two more cases came up: plain numbers instead of times, 1,000 from row to row (8,000,000), and numbers so close together, 1e-9 apart, that k is below the lower limit (0.000008).
- **The fix:** when the listener entered no k, the message says that the rows are too far apart (or too close together) for audification, how far apart they are on average, and to play the data as notes. A track with `audify` and no `k` has the same message; when its rows would play and only its `band` puts k outside, the message is about the band. A k that was entered keeps its message. In the calculator it is a note and no fault, without "cannot read this dataset", and it is announced only after the listener has emptied the field.
- **The limit:** no reason for 10^6 is recorded, neither in RFC-0007, its commit nor ADR-0029. Amendment 4 (2026-12-27, INFER) raises it to 10^10. Hourly data of ten years now play in 10.96 s and daily data of a year in 0.046 s, with a note that so short a sound may be heard as a click (below 0.2 s, INFER). Rows more than about 14 days apart, such as monthly ones or B05's file, are still told in words.
- **Precision at a large k:** none is lost. At the same k·fs, the resampler's output is bit-identical from k = 8,000 to 10^10. The even grid places the rows with an error of at most 6 × 10^-13 of full scale at any k; at most 6 of 87,672 samples then differ, in their last bit. Rendered at 48 kHz, ten years of hours have 526,032 frames, a peak of −21.01 dB (−18 dB, centred) and no NaN, and differ from the same values one second apart by at most 2 × 10^-14.
- **A limit that depends on k·fs and not on k:** the resampler's kernel ends at 4,096 taps on each side, so above 12.3 million rows a second (at 48 kHz) its low-pass is too weak. With white noise the error is 0.5% at 13 million rows a second and 19% at 50 million; below the limit it is 3 × 10^-8. Such a sound lasts at most 0.34 s (2^22 rows). The old bound allowed it too, for data with more than 12 rows a second. At the default k the rate is always 8,000.
- **In the real app (B05, 2026-12-27, Windows debug build of 1a1e681a):** ten years of hours last 10.959 s at k = 28,800,000, ten years of days 0.457 s and a year of days 0.046 s with the note on a click, both at k = 691,200,000. All three go out of the app, as Windows measures it. The first play of the 0.046 s was 19 dB quieter than the next three, because the start-up ramp (06 §10: 20 dB down, 500 ms) is longer than the sound. Monthly rows are refused with the reason, without a k. "Choose what to hear" refuses the ten years of hours: 87,672 notes at 3 a second last longer than the 6 hours that a Score may have, so at most 64,800 rows. The message advises to change the pace or "raise the budget", which the dialog cannot do. To audify such data, a person had to write the spec; F-324 repairs both ([worklog](../sdlc/worklog/2026-12-27-real-app-batch-552.md)).
- **Evidence:** `b05-real-app-runs.log`, scenario `libkeys`; tests `f_258_…` and `rfc_0007_amendment_4_…` in `sonarithm-curvasona`, `sonarithm-app`, `crates/sonarithm/tests/audify_slow.rs`, `apps/desktop/test/function.test.ts` and `apps/desktop/e2e/function.spec.ts`; the golden case `audify-slow` (20 weeks of hourly values from a formula, k = 28,800,000; rendered on Windows only so far). Seen in the real app
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** SDR-31, SDR-44, RFC-0007 amendments 3 and 4, ADR-0029, ADR-0030, C03-T08
- **Papers:** none

### F-290 · A function opened in the desktop app had no critical-point insights, because Quick spec never asked for them

- **Date:** 2026-12-06 · **Phase:** C03 (C03-T08c) · **Type:** engineering (integration gap) · **Status:** resolved in the app core; people could not reach it until F-291
- **Statement:** CURVASONA finds a function's zeros, extrema and asymptotes only when the spec asks for them (`analysis.detect: ["critical-points"]`). The facade's own function spec asks for them. But in the desktop app, `function_open` sets no spec, and Quick spec built its spec from the facade's generic `quick()`, which adds no analysis. So a function opened in the app had no insights: N and Shift+N in the chart explorer found nothing, and the function's cues had no earcons. The critical-point list still showed the points, from `function_open`'s reply, which hid the gap. Every unit and E2E test passed, because each covered one side.
- **The fix:** `sonarithm::function_analysis()` is the one analysis block. `function_spec` and the app core's `spec_quick` (for a function dataset only) both use it, so they cannot drift. Quick spec over other data is unchanged, shown by a snapshot taken with the old code.
- **Evidence:** a read of `origin/main` (`app/functions.rs`, `app/profiles.rs::spec_quick`, `compiler/pipeline.rs::detector_id`, `sonarithm/src/function.rs::function_spec`); `crates/sonarithm-app/tests/functions.rs::a11y_28_quick_spec_on_a_function_has_its_critical_points`; `tests/profiles.rs::c03_t08c_quick_spec_on_data_is_unchanged`.
- **Evidence level / confidence:** EV-C / Strong (read from the code; both tests pass, the snapshot taken with the old `spec_quick`)
- **Affects:** C03-T08c, T-18, A11Y-28; any later dataset kind that needs analysis by default
- **Papers:** none

### F-299 · When the window becomes narrow, a control in the Project region loses the focus to nothing

- **Date:** 2026-12-27 · **Phase:** B02-T06 · **Type:** accessibility · **Status:** fixed (with the second repair of F-248)
- **Statement:** In the narrow layout the frame shows one of Project, Workspace and Inspector, and starts with Workspace. If a button of the Project region has the focus while the window goes from 1280 to 640 px wide, its region is hidden and nothing has the focus any more. The app also starts with the focus in that region. A larger zoom makes the layout narrow in the same way, so a person who zooms in may lose their place; that was not tried.
- **Fix:** Narrow shows the region that has the focus. A focus that only the start had placed does not count: Narrow shows the workspace then, and the focus goes there. Where a new layout takes the focused control away, as when a side region becomes a rail in Medium, the focus stays in the region, on "Expand".
- **In the real app (B05, 2026-12-27, Windows debug build of 1a1e681a):** with the focus on a button of Project and in a field of the Inspector, a window that went from 1280 to 640, 1280, 1000, 640 and 1280 px kept the focus in its region and in view each time ([worklog](../sdlc/worklog/2026-12-27-real-app-batch-552.md)).
- **Evidence:** one throwaway test in Chromium and one in WebKit: `document.activeElement` was the button before and `body` after. Now `f_299_a_project_button_keeps_the_focus_when_the_window_gets_narrow` and its neighbours in `apps/desktop/e2e/text-size.spec.ts`, also for the Inspector and for larger text
- **Evidence level / confidence:** EV-C / Strong for the two browsers
- **Affects:** `Frame.tsx`; A11Y-05; WCAG 1.4.10, 2.4.3; seen while F-297 was looked into
- **Papers:** none

### F-298 · A timer in React Aria's dialogs could take the focus while a second dialog closed

- **Date:** 2026-12-27 · **Phase:** B02 · **Type:** accessibility · **Status:** resolved in the next batch (2026-12-27), in the UI; not tried with a screen reader
- **Statement:** After "Change keys" was saved in Preferences, the focus sometimes went to the Preferences dialog itself and not back to the button (a test in CI, WebKit). Three things have to meet. (1) If the last focus came from no key and no mouse, as one that a screen reader sets, React Aria counts the input as "virtual" and gives a new dialog its focus a frame later. (2) Its dialog effect runs twice; the second time the dialog still has no focus, so the effect starts a timer of 500 ms that is not cancelled. The timer is a workaround for VoiceOver on iOS: it focuses the dialog again if the dialog or nothing has the focus. (3) When the second dialog closes, nothing has the focus until a later frame, and with "virtual" input also until no CSS transition runs. If the timer ends in that gap, the first dialog takes the focus, and React Aria then leaves it there.
- **How wide the gap is:** 74 ms in one trace on one core. In three failed runs the timer ended 98 to 164 ms after the second dialog had gone. The second dialog has to close about 500 ms after the first opened, so a person will hardly meet it; a script, a macro or a slow machine can.
- **The fix:** `ModalDialog` gives the dialog its focus at once. React Aria then finds it there and starts no timer.
- **In the real app (B05, 2026-12-27, Windows debug build of 1a1e681a):** new keys saved, and Help closed, 0 to 900 ms after Preferences or its control was reached: the focus came back to the control in all 14 tries ([worklog](../sdlc/worklog/2026-12-27-real-app-batch-552.md)).
- **Evidence:** `apps/desktop/e2e/help.spec.ts::f_298_a_dialog_over_another_gives_the_focus_back_on_a_slow_machine`, which holds back the frames and lets the timers end, and fails in Chromium and WebKit without the fix; react-aria 3.54.0, `dialog/useDialog`, `focus/FocusScope` (`useRestoreFocus`), `interactions/focusSafely`. Numbers of the runs: [worklog](../sdlc/worklog/2026-12-27-webkit-repairs.md)
- **Evidence level / confidence:** EV-C / Strong (the call stack of the wrong focus was recorded)
- **Affects:** A11Y-05; WCAG 2.4.3; every dialog opened from a dialog
- **Papers:** none

### F-297 · A menu whose button was out of view opened out of view too

- **Date:** 2026-12-27 · **Phase:** B02 · **Type:** accessibility · **Status:** resolved in the next batch (2026-12-27), in the UI
- **Statement:** React Aria places a menu or a list of choices beside its button wherever the button is, and stops the page from scrolling. In a small window (320 × 256 px, 1280 × 1024 at 400 %) the page itself scrolls. If it had scrolled past the focused button, Enter opened the menu partly above the window: the first item of "File" was at -12 px and stayed there, although it had the focus. A select in a scrolled dialog did the same, with its first option as far up as -55 px. Both in Chromium and WebKit.
- **How it was found:** a test in CI failed in WebKit only, and stayed failed for 5 s. No scroll was undone, as was suspected. While the window shrank, WebKit scrolled the page by 53 px to the region that has the focus at the start, past the "File" button, which the test then focused and pressed within 4 ms, before WebKit had scrolled to it. A person meets the same by scrolling with the wheel and then pressing Enter.
- **Two faults in one test:** its check took the box of the page for a region that scrolls. In that state it called the last item out of view, which was visible, and so stopped before the first item, which was not.
- **The fix:** a menu and a select bring their button into view as they open, before React Aria measures its place (`TriggerInView`). The combo box is not changed: the browser brings its text field into view while one types, and React Aria closes its list when something around it scrolls. The app does not use it yet.
- **In the real app (B05, 2026-12-27, Windows debug build of 1a1e681a, 640 x 480 px, 200 % text):** with the page and the dialog scrolled away by the wheel, the File menu and the list of Theme opened in view, and the four keys kept the focused item in view ([worklog](../sdlc/worklog/2026-12-27-real-app-batch-552.md)).
- **Evidence:** `f_297_*` in `apps/desktop/e2e/list-keys.spec.ts`, which fail in both browsers without the fix; react-aria 3.54.0, `overlays/calculatePosition`, `overlays/usePreventScroll`
- **Evidence level / confidence:** EV-C / Strong for Chromium and Playwright's WebKit on Windows
- **Affects:** A11Y-05; WCAG 1.4.10, 2.4.7
- **Papers:** none

### F-296 · With larger text, the rows of the tables kept their height in pixels while their cells grew

- **Date:** 2026-12-27 · **Phase:** B04-T05, B02 · **Type:** accessibility · **Status:** resolved in the next batch (2026-12-27), in the UI; not tried in the real app
- **Statement:** At 200 % text the column headings of the data table and the points were cut in half, and the focus ring of a cell went around two rows (found by the PLOTSONA lane in Chromium, while it repaired F-248). React Aria's virtualized layout takes the row height in pixels, and `DataTable` gave it a fixed 24, while the cells are `--row-compact`, 1.5rem. At 100 % both are the same, which is why nothing showed it.
- **The fix:** `DataTable` measures an element of the token's height and follows it, also when the text size changes while the app is open.
- **Evidence:** `apps/desktop/e2e/table.spec.ts::wcag_1_4_4_the_rows_of_the_table_grow_with_the_text`, which fails without the fix
- **Evidence level / confidence:** EV-C / Strong for Chromium and Playwright's WebKit on Windows
- **Affects:** WCAG 1.4.4, 2.4.7; F-248; any size in pixels that is handed to a layout beside tokens in rem

### F-295 · In the data table, Page Up, Page Down, Home and End could leave the focused cell out of view, and one of the causes hid another

- **Date:** 2026-12-27 · **Phase:** B04-T05 · **Type:** accessibility · **Status:** resolved in the next batch (2026-12-27), in the UI; checked in the real app on Windows, not on a Mac or with a screen reader
- **Statement:** Page Down in the table moved the focus to a cell above the visible rows (found by the PLOTSONA lane in Chromium, at 1280 × 800 and 640 × 480 px). Four faults were behind it. (1) React Aria moves the focus and scrolls to it for these four keys, but does not stop the browser from scrolling for the same key; it does for the arrows. In Chromium, End went to the row's last cell and the table to its last row, about 23,700 px further down. (2) The grid was not its own scroll container, so React Aria measured a page wrongly; this was already changed for "Find in the table". (3) The header stays in view over the rows, and a row reached upwards was scrolled to a place under it. (4) React Aria's table layout takes a row whose key is the number 0 for no row, so the first row is not rendered when it is out of view: a key that goes to it moved React Aria's own mark and left the real focus where it was.
- **The trap:** fault 1 hid fault 4. The browser's own scroll for Ctrl+Home brought the first row back, and then the focus reached it. With fault 1 fixed alone, Ctrl+Home did nothing. The trace of every key before and after the change showed it; a test of Page Down alone would have passed.
- **Also found:** on a Mac, React Aria's grid has no key for the first and last cell of the table: Cmd+Home and Cmd+End did nothing when the rows they go to were already loaded, so never in a table of up to 1,000 rows. Seen with a Mac's platform emulated in WebKit, not on a Mac. The table component now does it (below).
- **The fix:** `ownScrollKeys` (`packages/ui/src/components/scroll-keys.ts`), the `ref` of every React Aria collection we use, stops the browser's scroll for the four keys. `DataTable` gives React Aria text keys, scrolls a row to below the header (`scroll-margin`), and makes the jump on a Mac through React Aria's own table state, for the data table and the points, from a column header too.
- **The lists had it too (checked the same day):** the browser scrolled as well in the critical points, the problems of a spec, the lists in dialogs, the options of a select and the menus; not in the command palette. In the critical points, with sections of the Inspector open above, Home left the focused point about 1,300 px below the view; in the others the focus stayed in view only because the list is all there is in its region.
- **A fault that the first fix made:** React Aria does not count a key with Ctrl or Cmd as use of the keyboard. After a mouse click, Ctrl+End then moved the focus without scrolling to it and without a focus ring; the browser's own scroll had hidden the first half. The helper now says that the keyboard is in use (`setInteractionModality`).
- **Also:** a menu did not scroll, so in a very small window (320 × 256 px, 1280 × 1024 at 400 %) its last items could not be seen.
- **In a window lower than the table (found by a review in the PLOTSONA lane, then reproduced):** React Aria renders only the rows inside the browser's window. A jump to other rows looked for a row that was not rendered and gave up, but its range was said: at 1280 × 300 px, Ctrl+Home from the last rows left the focus on row 1,000, about 23,800 px out of view, with "Rows 1 to 1,000". The jump now brings the row's place into view before it looks for the row.
- **The points table had it too, and is repaired:** with the focus in the forms below the table, in a window of 640 × 480 px with 200 % text, "Next point of lowest confidence" left the focus where it was, and after "Delete point" it was lost. The row's place is brought into view first there as well (`PointsView.tsx`).
- **A mouse that moved during the jump (found in CI's kind of run by the PLOTSONA lane):** when other rows come, React Aria asks for a scroll to the cell that had the focus before, in the next frame, and takes that back only while the keyboard counts as in use. A mouse move ends that. The old cell was then gone, its measures were 0, and the table scrolled about 125 px away from the focused cell, which had no focus ring. WebKit makes such a move itself when the rows change under a resting mouse, so Ctrl+End after a click failed in about one of ten runs there. With the move made by the test it fails every time, in Chromium too. `focusInView` now says that the keyboard is in use and scrolls once more in the next frame. The points table had it too, and more: with the focus on the last row, a point put back above it by an undo pushed the row out of view, also without a mouse. When the focused point itself went, or after a delete, a mouse move cost the row its focus ring, and in one case its place. The points table now uses `focusInView` as well, also after its rows change under a focused row (`f_295_*` in `points.spec.ts`).
- **With react-aria 3.54.0 and react-stately 3.52.0 (Chromium, each part switched off in turn):** the text row keys and the keyboard modality are still needed, six tests fail without either. The library now stops the browser's scroll for these keys when it has a use for them, and has Cmd+Home and Cmd+End.
- **In the real app (B05, 2026-12-27, Windows debug build of 462ce430, nobody at the laptop):** Page Up, Page Down, Home, End, Ctrl+Home and Ctrl+End keep the focused cell of a table of 3,000 rows in view, also after a mouse click and from a heading. In the File menu, the options of "Look in", 190 critical points and 261 problems of a spec, the focused item stays in view too.
- **In the real app again (B05, 2026-12-27, Windows debug build of 1a1e681a):** Ctrl+End after a click, with mouse moves in the page all the time, 12 times: row 3,000, in view, with its ring. In the points table a delete, an undo with the focus on the last row, and both for the last point left the focused row in view with its ring, with the mouse still and moving ([worklog](../sdlc/worklog/2026-12-27-real-app-batch-552.md)).
- **Not checked:** a real Mac. In a list that does not scroll by itself, React Aria takes Page Down to the last item, so among many critical points it is the same as End.
- **Evidence:** `f_295_*` in `apps/desktop/e2e/table.spec.ts`, `list-keys.spec.ts` and `points.spec.ts`; react-aria 3.53.1, `selection/useSelectableCollection` (the page keys return `false`, the arrows do not); react-stately 3.51.0, `layout/TableLayout` (`while (layoutInfo && layoutInfo.parentKey)`)
- **Evidence level / confidence:** EV-C / Strong for Chromium and Playwright's WebKit on Windows
- **Affects:** keyboard §5.6; A11Y-05; every use of React Aria's virtualized Table with numbers as keys

### F-294 · While a dialog, a menu or a list was open, the announcer spoke into a part of the page that no screen reader could reach

- **Date:** 2026-12-27 · **Phase:** B03-T04, B02 · **Type:** accessibility · **Status:** resolved in #547 (2026-12-27), in the UI. **No screen reader was tried, before or after the fix**
- **Statement:** React Aria makes everything outside an open dialog, menu or list `inert`, and what is inert is not in the accessibility tree. The announcer's two live regions are outside. So on the live-region route, which is the default, nothing it said while something was open was given to a screen reader: the palette's "3 commands", an export's start, result and failure, the anchors and checks of a chart image, the message in the setup of Listen live that data has come, and a refused Open in New function. The app core's own announcements, errors among them, were lost the same way. Alerts inside a dialog were not affected, nor was the native route.
- **Checked:** in Chromium, with the palette open: the region held "3 commands" and was inert, and the browser's accessibility tree did not have the text. With the fix it is there.
- **Why the tests passed:** they read the region's text in the page, which was right. A text in the page is not a text in the accessibility tree.
- **The fix:** the regions carry `data-live-announcer="true"`, which React Aria leaves out when it hides the rest, as it does for its own announcer.
- **What now would come twice:** every dialog was read through for it. Two were found. (a) New function: when Open refused what the focused field held, the announcer said the reason and the field's description changed to the same words, which NVDA reads again by itself (F-238). The reason is now shown beside the field while it has the focus, and marks and describes the field once the focus has left it. Enter pressed before the check of the last typing now asks for that check first; it gave an alert and then the description. (b) A chart image: "x1 added." was said again at the start of the checks it changed, when those came later than the 50 ms the announcer collects for. The checks now come without it.
- **What stays, to be heard with a screen reader:** (1) the palette's count comes together with the active result's name. (2) The braille switch in Preferences: the switch says "on", and the app core says "Braille on". (3) "Choose what to hear" that fails while a live stream is heard: its alert says that the stream is no longer heard, and the app core says that listening has stopped. (4) A first sound that fails is undone, and the app core says the mode each time it changes: "Analysis mode." and back, beside an alert that says nothing was changed. The same undo after a failed "Listen live" says a mode whose change to monitoring was not said. (5) What the app core says about a live stream is now also heard while a dialog is open, politely.
- **Evidence:** `apps/desktop/e2e/announcer.spec.ts` (`a11y_17_an_announcement_is_not_hidden_behind_an_open_*`), which fails without the fix; `function.spec.ts` (`c03_t08b_an_empty_number_field_is_refused_in_words`, `b03_t09_with_speech_off_typing_an_expression_changes_nothing_a_screen_reader_reads`, `f_294_*`); `calibrate.spec.ts`; react-aria 3.53.1, `ariaHideOutside`
- **Evidence level / confidence:** EV-C / Strong that the text was not in Chromium's accessibility tree and now is; what a screen reader says is not known
- **Affects:** 08 §4; A11Y-17, A11Y-24; B03-T04, B05-T05, C02-T10, C03-T08
- **Papers:** none yet

### F-293 · The explorer answered a question with silence, and showed dates as day numbers

- **Date:** 2026-12-26 · **Phase:** B03, B04 · **Type:** engineering (accessibility) · **Status:** resolved in the code; not yet checked in the built app
- **Statement:** Found by driving the built app over a CSV with dates. (1) After a visit to a point, D and then "Maximum" said nothing. The cursor remembers its series on the dataset, but the verb behind the query works only inside one, so it refused. The refusal was worded as an earcon's text, which terse mode does not speak, and the reply still said `queued: true`. (2) The breadcrumb called 1 January 2026 "20454", while the announcement for the same point said "Jan 1". The plot's axis, its shown range and the range said after each zoom did the same, and "Go to x" asked for the day's number.
- **Why it was missed:** the announcements were right, and they are what the tests check; the test host's x is a plain number of seconds, so no browser test ever showed a date.
- **The fix:** a query looks at the node the cursor stands on, not at the series it remembers; a refused query is a response, spoken at both verbosities. One wording for dates: the app core's composer for the cursor's place, and `plot/calendar.ts` for the plot and for typing a date. The mock host has a file with dates.
- **Trap:** the plot's tiles hold instants in the column's own unit (ms, µs or ns), while the navigation tree has seconds.
- **Evidence:** `crates/engines/sonarithm-audaxis/tests/announce.rs::keyboard_7_every_query_answers_at_every_level`; `crates/sonarithm-app/tests/explorer_answers.rs`; `apps/desktop/test/calendar.test.ts`; `apps/desktop/e2e/plot.spec.ts` ("over dates")
- **Evidence level / confidence:** EV-C / Strong for the fault (seen in the built app, cause read from the code); the Rust tests were written without being run
- **Affects:** keyboard §4.2, §6, §7; A11Y-07, A11Y-11, A11Y-22

### F-292 · The global play key did nothing while a button had the focus

- **Date:** 2026-12-26 · **Phase:** B05 (B02-T07's dispatcher) · **Type:** engineering (keyboard) · **Status:** resolved in the UI; not yet checked in the built app
- **Statement:** Ctrl+Shift+Space (Cmd+Shift+Space) plays or pauses from anywhere (keyboard §5.1), but not from a focused button. React Aria's buttons take Space and Enter for a press whatever modifier is held, and stop the event there; the app's one key listener waits at the window, where it never came. So "Choose what to hear" from the File menu gave the focus back to File, and the play key then did nothing.
- **How it was found:** a dry run of the driver for the real-app check, which presses the keys a person would press, one after the other. Every test of the play key had first focused the chart explorer, which is no button.
- **The fix:** Space and Enter with Ctrl, Cmd or Alt are read on the way down (capture), before a button sees them. Without a modifier they stay the button's.
- **Evidence:** `apps/desktop/e2e/transport.spec.ts::a11y_05_the_play_key_plays_while_any_button_has_the_focus`; `src/commands/context.tsx::useKeymap`
- **Evidence level / confidence:** EV-C / Strong (seen in Chromium with the mock host, and gone after the fix)
- **Affects:** KB-01, A11Y-05, B02-T07, any chord of Space or Enter a user binds

### F-291 · The desktop app could open data but not make a sound from it, and the mock host hid this

- **Date:** 2026-12-26 · **Phase:** B05, C03 · **Type:** engineering (integration gap, test method) · **Status:** resolved, and checked in the built app; what that check found is listed below
- **Statement:** The app core makes a first spec with `spec_quick`, but no UI code ever sent it. After opening a CSV or a function, a person could not play or explore it unless they wrote a JSON spec by hand. Play was disabled with no reason that a screen reader could reach, the explorer's keys did nothing silently, and three texts named a "Quick spec" command that did not exist. Chart files were not affected: they bring their own spec.
- **Why the tests passed:** the mock host was more generous than the app core. It played and explored any dataset, and reached a function's critical points, without a compiled spec. T-18's test passed in this way, and F-290's "resolved" and its changelog entry relied on it. The author of that entry (this lane) made the mistake.
- **The fix:** "Choose what to hear" (keyboard §5.15). The mock host now refuses what the app core refuses, with its codes: play, seek and loop (`SNR-APP-004`), explore (`SNR-APP-090`), export and compile without a spec. 20 of the 248 Chromium tests that were run then failed: T-18 now goes through the dialog, and the others (braille, explorer, export, cursor, points) declare a session that starts with a chosen sound.
- **Found on the way, open:** (1) `spec_quick` needs two number or date fields, so a table of text months and one number column has no first sound. (2) Undo, Redo, the Inspector's edits and the calculator's Apply do not compile, so Play keeps the old sound; nothing says so. The audification calculator even says "Track a now plays at speed-up k …" after such an edit. (Since F-324 the calculator's Apply compiles, so this is true; the rest is open.)
- **Lesson:** a mock that succeeds where the real host refuses hides exactly the missing step. A mock host needs the refusals before the successes.
- **Checked in the built app (2026-12-26, a Windows debug build of 18d88003):** by keyboard, over WebView2's debugging port. A CSV with dates, one with text and gaps, one without numbers, a function, replace and Undo, save, close, reopen and play all work: the app core's playhead moves on a real device, and the explorer's values are the file's. The mock host had hidden three more faults: (3) a column name that is no valid track ID, such as "Temp (°C)", made no sound (`SNR-SPEC-012`), and the dialog closed on it with an error code; it now stays open, undoes the edit and says why, and the mock has such names; (4) a function's sound is 335 seconds long, its 1,000 samples at 3 a second; (5) the explorer says "-0" at a zero. (3)'s cause, (4) and (5) are the app core's.
- **Evidence:** `apps/desktop/e2e/quick.spec.ts`; `apps/desktop/test/quick.test.ts`; the refusals in `crates/sonarithm-app/src/transport.rs::require_score` and `src/app/nav.rs`
- **Evidence level / confidence:** EV-C / Strong for the gap (read from the code; no UI call existed); the fix is tested against the mock host only
- **Affects:** B05, C03-T08c, T-18, v0.4.0, NFR-12

### F-280 · A shaper cannot see the spec, so AXONOTE is built for each spec and joins only compiles that use `music.quantize`

- **Date:** 2026-12-06 · **Phase:** C04-T02 · **Type:** engineering (architecture) · **Status:** resolved in code; no contract change
- **Statement:** `Shaper::shape(score, cx)` (ADR-0014) receives the Score and the compile context, but not the spec. The Quantize shaper needs the spec's scale and tuning. AXONOTE therefore holds them itself: `Axonote::for_spec(&json)` builds the engine for one spec, and the facade registers it only when `music.quantize` is present (`sonarithm_axonote::is_used_by`), as it does CURVASONA and ECHOMETRIC (F-197). If it were registered for every compile, the compiler would run and record a Quantize stage in every Presentation Score, which would change the hashes of Scores it does not touch (05 §4, #434).
- **Reading:** the Score IR, the spec and the core traits stay unchanged. A future shaper that needs spec input faces the same choice: build per spec, or add a defaulted trait method that takes the whole spec, as `ContextProvider::context_tracks` already does (B03-T05). The second option is an ADR-0014 amendment.
- **Also decided:** quantization moves only `Data` tracks' note and glide pitches, within the track's resolved range (05 §4.2 invariant 3). Context tracks keep their pitches, so the dynamic reference tone still marks the data's true extreme (SDR-17). This is a design choice, not evidence, and C04-T09's listening check (HP-21) can revisit it.
- **Evidence:** `crates/engines/sonarithm-axonote/tests/quantize.rs` (`a_spec_without_music_registers_nothing`, `sdr_10_quantization_never_runs_in_analysis_mode`); `crates/sonarithm/tests/facade.rs` (`sdr_10_presentation_quantizes_through_the_facade`)
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 07 AXONOTE; 05 §2; ADR-0014 (no change)
- **Papers:** none

### F-281 · `just` tuning stays reserved: C04-T02 shipped no cited 5-limit ratio table

- **Date:** 2026-12-06 · **Phase:** C04-T02 · **Type:** research gap · **Status:** open (RFC-0004 Q13)
- **Statement:** RFC-0004 Q13 accepts `just` only with a cited ratio table. Several 5-limit tables are in use, and they differ in the tritone and the minor seventh. C04-T02 was done offline and verified no source, so it ships `12-TET` and custom cents only. The spec crate keeps refusing `just` with `SNR-SPEC-044`, and AXONOTE refuses it the same way (`ScaleError::InvalidTuning`). A user who wants just intonation can write its twelve cents as a custom tuning.
- **Reading:** adding `just` later is a minor spec version with a cited table (TODO(verify)), not a change to the snapping code.
- **Evidence:** `scales::tests::rfc_0004_refusals_match_the_spec_codes`
- **Evidence level / confidence:** n/a (gap)
- **Affects:** RFC-0004 §7 and Q13; C04-T09's tuning picker
- **Papers:** none

### F-282 · Stems sum to the master only if they share the master limiter's gain, and `limitedFrames == 0` does not prove the limiter left the audio alone

- **Date:** 2026-12-06 · **Phase:** C04-T07 · **Type:** engineering (DSP, determinism) · **Status:** resolved in code (unbuilt at the time of writing; tests in `sonarithm-render` `offline.rs` and `sonarithm-export/tests/stems.rs`)
- **Statement:** the master true-peak limiter is the only nonlinear stage between the buses and the file. Its output is the delayed input times one gain per frame, and that gain is computed from the summed, stereo-linked master. Two naive ways to make stems would not sum to the master:
  - **Mute the other buses and render again.** Each such render runs its own limiter, with a different gain.
  - **Skip the limiter for stems.** This also shifts the stems by the limiter's latency.
  
  Worse, "the limiter never engaged" is not the safe case it looks like. `engaged_frames` counts frames with a gain below 0.999. After any engagement, the one-pole release (100 ms) takes about a second to climb back to exactly 1.0, and those frames are not counted. A gain of 0.9999 on a 0.5 sample is an error of 5e-5, about −86 dBFS, which is outside the −90 dBFS golden tolerance.
- **The fix:** stems are taken from the master render itself. `TruePeakLimiter::process_tapped` applies the master's delay and per-frame gain to a second stereo signal, the bus's part of the master, scaled by the same smoothed bus, master and duck gains. Stems also share the master's normalization gain. The sum then equals the master up to f32 rounding, whether or not the limiter engaged.
- **The cost:** a stem played alone carries limiting that the master needed, so it can "pump" where the master was loud.
- **Manifest:** listing stems needs manifest version 4. To avoid moving the 91 committed replication records and every existing manifest hash, a manifest now records the lowest version that can read it, as the Score IR does (RFC-0007 §4).
- **Evidence:** `crates/sonarithm-dsp/src/limiter.rs` (`process`, `ENGAGED`, `RELEASE`); the tests `tapped_parts_sum_to_the_limited_master`, `stems_sum_to_the_master_under_limiting` and `fr_102_stems_sum_to_the_master`
- **Evidence level / confidence:** EV-C / Strong by analysis; the tests confirm it once built
- **Affects:** 06 §7; ADR-0013 (amendment 2026-12-06); `sonarithm-dsp`, `sonarithm-render`, `sonarithm-export`
- **Papers:** none

### F-283 · rustysynth allocates nothing on the real-time path, but computes with the `std` float functions

- **Date:** 2026-12-07 · **Phase:** C04-T04 (spike) · **Type:** engineering (real-time safety, determinism) · **Status:** resolved by design (ADR-0013 and ADR-0014 amendments, 2026-12-07)
- **Statement:**
  - **Allocations.** rustysynth 1.3.8, release build, measured with `allocation-counter`, made 0 allocations in each of: `note_on` on 15 channels, pitch bend, the RPN-0 bend range, 200 render blocks while notes sounded, `note_off` with its release, 64 `note_on`s past its polyphony, and `note_off_all`. A control allocation inside the measured closure was counted, so the counter was live.
  - **Source read.** It allocates only in its constructors: channels, the voice pool, and its block, reverb and chorus buffers.
  - **Platform dependence.** It computes with `std` `powf`, `exp`, `sin`, `cos` and `log10` (11 call sites), whose last bits may differ between platforms.
  - **Internal block.** It renders in internal blocks of 64 frames.
- **Reading:** it can be the real-time SoundFont voice without a pre-render buffer. SoundFont audio is deterministic on one platform but only within the golden tolerance across platforms, so ADR-0013 now says so and the Score and manifest never depend on the synth. Note onsets fall on its 64-frame grid, which is fixed from the start of the stream, so the output does not depend on the render block size.
- **Evidence:** the spike in the shared session notes (`c04-rustysynth-spike/src/main.rs`, a self-written looped-sine SF2); the rustysynth 1.3.8 source (`synthesizer.rs`, `voice.rs`, `voice_collection.rs`)
- **Evidence level / confidence:** EV-C / Strong on Windows x86_64; other platforms TODO(verify) with the C04-T04 allocation test in CI
- **Affects:** C04-T04; ADR-0013; ADR-0014; 06 §12
- **Papers:** none

### F-284 · A crafted SoundFont makes rustysynth read out of bounds while playing, so every region is checked before use

- **Date:** 2026-12-07 · **Phase:** C04-T04 · **Type:** engineering (robustness, real-time safety, fuzzing) · **Status:** fixed in code; seeded fuzz re-run pending (unbuilt at the time of writing)
- **Statement:**
  - **Before the seed.** An unseeded 2-minute run of `sf2_prepare` (3.65 M runs) found nothing, because random bytes rarely pass the RIFF structure check.
  - **After the seed.** With a valid SF2 seed, it panicked within about 13 s in rustysynth 1.3.8 `oscillator.rs:155`, an out-of-bounds index in the looping reader, while the target played the file.
  - **The cause.** rustysynth checks none of a region's sample and loop points (after generator offsets) against the sample data. Its looping reader steps back by one loop length at most per sample. So a loop past the data, a start beyond the loop's end, or a loop shorter than the per-sample step at a high pitch reads past the data. The panic is in `render`, so it would happen on the audio thread.
  - **No artifact.** libFuzzer wrote no crash artifact on Windows, because the panic aborted first. The corpus that reproduces it is kept in the shared session notes.
- **The fix:** `prepare` now walks every region the chosen preset can play (`soundfont/regions.rs`) and refuses the file with `SNR-ENG-521` unless all of these hold:
  - `0 ≤ start < end < len`;
  - for a looping region: `0 ≤ start_loop`, `end_loop ≤ len` and `start < end_loop`;
  - the loop is longer than the largest per-sample step plus one.

  The largest step comes from the top of the region's key range, plus the ±2-semitone bend and its pitch-modulation depths, through its tunings and root key. It assumes the lowest output rate SoundFont voices play at, 22.05 kHz. Below that rate the voices are silent.
- **Evidence:** `tests/soundfont.rs` (`f_284_*`); the seeded fuzz run and its corpus
- **Evidence level / confidence:** EV-C / Strong for the cause (the code read matches the panic site); the fix TODO(verify) with a seeded fuzz run
- **Affects:** C04-T04; 12 §6; the `sf2_prepare` fuzz target
- **Papers:** none

### F-285 · A Python dict spec with a relative SoundFont path rendered with the mallet, with no error and no trace in the manifest

- **Date:** 2026-12-26 · **Phase:** C04-T04 · **Type:** engineering (provenance, silent fallback) · **Status:** fixed
- **Statement:**
  - **What happened.** A spec built from a dict or from text has no folder, so its relative SoundFont path was not read. The instrument was listed as `unresolved`, which the desktop app reports, but no other caller looked. Python's `render` and `wav`, and the Rust facade, played the mallet and returned normally.
  - **No trace.** The manifest was version 3, with no instruments: the same as that of a spec that never named one.
  - **The cause.** The rule was written for the app, where a warning is spoken. A library has no listener to tell, so there the same rule hid the change.
- **The fix:** every render refuses an unresolved instrument (`SNR-RENDER-002`), and Python specs take `base_dir`
- **Evidence:** `crates/sonarithm/tests/soundfont.rs`; `bindings/python/tests/test_sonarithm.py`
- **Evidence level / confidence:** EV-C / Strong (reproduced before the fix, tested after it)
- **Affects:** C04-T04; ADR-0014 amendment 2026-12-26
- **Papers:** none

### F-286 · A settings file the app could not use was overwritten without a copy, and one from a newer version left speech impossible to turn off

- **Date:** 2026-12-26 · **Phase:** B01-T08 (B01-T01 code) · **Type:** engineering (data loss, accessibility) · **Status:** resolved (#546), in the app core and the page; not yet heard with a screen reader
- **Statement:** found while planning how to show the settings notices of F-239.
  - **Lost settings.** A damaged `settings.json` was overwritten at the start when the last good copy was readable, and otherwise at the next save. A file with one unknown field or invalid value went to `settings.json.bak` at the next save and was overwritten there by the one after; each toggle in the chart explorer is a save. A file that another program had locked counted as damaged too.
  - **Speech that could not be turned off.** With a file from a newer version, which is rightly never written to, every command that changes a setting failed, because it saved before it applied. That includes the speech, sonification, braille and visual toggles and the output device.
  - **The cause.** Saving and applying were one step, and the tests looked at the store alone: they checked that a newer file is not overwritten, not what the user can still do.
- **The fix:** a file that cannot be used is copied before it is replaced, one that cannot be read is left alone, and changes that cannot be saved apply for the session, which is said once
- **Evidence:** tests in `crates/sonarithm-app/src/settings.rs` and `crates/sonarithm-app/tests/settings_notices.rs`, run on Windows. With saving put back before applying, `a11y_10_speech_turns_off_with_a_newer_file_on_disk` and two others fail with `SNR-APP-012` and `SNR-APP-010`. The lost settings were read in the code and not reproduced
- **Evidence level / confidence:** EV-C / Strong for the speech toggle, Moderate for the lost settings
- **Affects:** NFR-11; A11Y-10; ADR-0017 "Settings notices"
- **Papers:** none

### F-287 · A sound that was already playing did not follow a change of speed

- **Date:** 2026-12-27 · **Phase:** C04 lane (affects A05, B06-T07) · **Type:** engineering (audio engine) · **Status:** resolved in #547 (2026-12-27), checked in the real app
- **Statement:** a change of speed moved only the transport. A glide, an audified series and a held note kept the speed they had started with, so the sound and the playhead were out of step until the sound ended. Slowed down, the end of the data came too early; sped up, it was never heard. Notes that start after the change were right. No test changed the speed while something sounded.
- **Measured before the fix:** by B05 in the real app, a file of 13.3 s with louder rows from about 10 s. Slowed to half at 2.7 s they were heard at 6.29 s; doubled at 3.0 s, never. Live, a glide was silent for about 0.6 s after each catch-up.
- **Fix:** the sounding voices of a track follow at the start of the next block (06 §5), also through a plan swap (06 §4). SoundFont notes were right already, because the graph releases them on the score position.
- **What the review found:** the first version passed all its tests, and three rounds of reading by other agents still found faults, most of them where a change of speed meets the end of a sound or a plan swap: an audified series that ran out of samples under its release, notes cut off or struck again by the swap. Breaking each part of the fix on purpose showed which parts no test held.
- **In the real app with the fix** (B05, 2026-12-27, Windows build of 611fdaa6, real output at −60 dB, from the meter; changes 1 to 0.5, 1 to 2, 1 to 1.5, and 1 to 2 to 0.5 to 1): the louder rows of the continuous sound were heard at 9.86 to 9.95 s (9.88 s without a change), those of the audified series at 9.02 to 9.14 s (9.06 s), and the long note ended at 6.00 to 6.07 s (6.03 s). The background of monitoring mode kept its level to the end at 0.5 and 2. Live, in bursts of 30 rows every 6 s, the continuous sound had no silence while the position moved, and all 280 rows were passed. No underrun. Not checked there: clicks at the change, the pitch, SoundFont instruments. Other sessions' tests ran beside it.
- **Limits:** a soft-pad note or an earcon with a long attack is silent when the speed leaves it less than its attack and release, below about 320 ms at speed 4. Notes that start at that speed already were; one that has just started now is too. What to do about it is OD-38. An audified series shorter than its two ramps (10 ms at normal speed) is read more slowly after a plan swap than before it, so that it does not run out.
- **Evidence:** the tests `f_287_*`, `sdr_22_a_change_of_speed_does_not_click`, `issue_443_a_speed_up_does_not_stack_held_notes` and `rt_a_change_of_speed_never_allocates_on_the_audio_thread` in `sonarithm-render`, on Windows
- **Evidence level / confidence:** EV-C / Strong for the cause. One person has listened to the fix (2026-12-27, 611fdaa6): a constructed wave as one continuous sound for a minute, changed from 1 to 2, to 0.5 and back to 1 while it sounded; they heard it change smoothly, without clicks or gaps. Held notes and audified data were not listened to
- **Affects:** 06 §5, FR-050, SDR-22
- **Papers:** none

### F-288 · One page of a large sorted table keeps every other command waiting for about 0.18 s

- **Date:** 2026-12-27 · **Phase:** C04 lane (affects B04-T05, B01) · **Type:** engineering (desktop app) · **Status:** open, planned after v0.4.0
- **Statement:** The data table asks for its rows in pages. For a sorted table, `table_page` puts all rows in order for each page and then returns the few that were asked for. With 1M rows × 5 columns, sorted by a float column, a page of 1,000 rows takes 177 ms. The desktop host runs it under its lock on the app core, so every other command waits as long, "Stop all audio" too (A11Y-15), again with each page that scrolling or a jump needs. The search in the table takes longer (0.28 s in the same order) but does not hold the lock.
- **Proposal:** the same way out as for the search (ADR-0017 "Finding a cell"): the host takes the table under the lock, which shares its data, and makes the page after releasing it, on a thread for blocking work. Keeping the order of the last sort would also save the time itself; that needs memory for one index per row and a rule for when it is out of date.
- **Evidence:** `cargo bench -p sonarithm-data --bench find_cell`, case `page, sorted`: 165 to 184 ms, median 177 ms, criterion 0.8.2, release, 10 samples, on HW-01 with the processor about 60 % busy with other work; `apps/desktop/src-tauri/src/commands.rs` (`ipc_binary`). The wait itself was read from the code, not measured in the app.
- **Evidence level / confidence:** EV-C / Moderate (one computer, under load)
- **Affects:** A11Y-15, FR-046, ADR-0017
- **Papers:** none

### F-289 · With jiff 1.0 the last day of the calendar would have been shown as a missing value

- **Date:** 2026-12-27 · **Phase:** Maintenance (affects A04, B04-T05) · **Type:** engineering (data) · **Status:** repaired in the pull request that brings jiff 1.0; no release had it
- **Statement:** A `jiff::Timestamp` ends almost 26 hours before the calendar does, at 9999-12-30T22:00:00.999999999Z, so that it has a date in every time zone. jiff-core 0.1.1, used until now, did not keep to that and still wrote the last day; from the year 10000 on it panicked. The new version refuses such a value. The data table then shows "no value" for 9999-12-31, which databases often write for "no end", and a search for missing values would find it.
- **How it was found:** all tests passed with the new version, and so did the regression test for the panic, which took "no text" for right. A program outside the repository then gave both versions the same millions of values through copies of our four functions. The first comparison found nothing and was wrong: it had been built with a newer `jiff-core` than our lockfile has. It was noticed because a difference that had to be there, the panic, was missing.
- **Result of the comparison:** reading ISO dates (6 million texts, many damaged on purpose) and 14 custom formats (7 million), and writing days, are the same in both versions. Writing timestamps differs only in the last and first 26 hours of the calendar and beyond it.
- **Repair:** `timestamp_text` in `sonarithm-data` counts in the calendar and not in `jiff::Timestamp`. It gives the old text for all of 7.3 million values in the four Arrow units, and none outside the years -9999 to 9999. The table and its search share it. Announcements use AUDAXIS's own calendar and were right.
- **In the real app (B05, 2026-12-27, 462ce430):** the table shows 9999-12-31T23:59:59Z from a CSV file.
- **Limits:** a timestamp or a date outside those years is still shown as "no value" in the table, although there is one, and AUDAXIS has no words for it. That was so before (the timestamp could also panic). An unsigned integer beyond 64 signed bits is shown as "no value" too.
- **Evidence:** the tests `f_289_*` in `crates/sonarithm-data/src/view.rs`, whose expected texts are written out and not computed with jiff; jiff 0.2.38 with jiff-core 0.1.1 against jiff 1.0.3 with jiff-core 1.0.2, on Windows
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 03 §7, FR-046; how dependency updates are checked: compare the old and the new version on the calls we make, with the versions of both lockfiles, and with a difference that must show
- **Papers:** none

### F-300 · A project file could carry a private dataset that nothing on screen had mentioned

- **Date:** 2026-12-26 · **Phase:** B05-T09 · **Type:** engineering (privacy, accessibility) · **Status:** fixed in the UI; the core parts are F-302 and F-303
- **Statement:**
  - **What happened.** The session keeps every opened dataset, and a save with "Include the data" copies all of them into the project file. The workspace shows one dataset at a time. No view listed the others or could close them, and the save dialogs said "the data" without naming it. Someone who opened a private file, then another, and shared the project would have shared both unknowingly.
  - **Why no test saw it.** `dataset_close` has a sender (the chart image dialog), so the reachability test (F-239) passed. A sender in one place does not mean a user can reach the action where they need it. The gap was found by asking what a user cannot do, not by asking which commands are unused.
- **The fix:** the Project region lists every open dataset with Show and Close. Save as names each file, and the ones the spec does not use, which can be closed there
- **Autosaves:** a close also writes a new autosave at once and deletes the session's older ones, so a crash does not bring back a file that was closed on purpose (RFC-0002 §15). Its tests fail without this step, and `f_300_a_closed_dataset_is_in_no_autosave` passed 50 of 50 runs on Windows
- **Evidence:** `apps/desktop/e2e/open-data.spec.ts`, `apps/desktop/test/open-data.test.ts` (`f_300_*`)
- **Evidence level / confidence:** EV-C / Strong for the cause (code read); the wording is not yet checked with screen-reader users
- **Affects:** B05-T09; keyboard §5.7 and §5.14
- **Papers:** none

### F-301 · A choice made once kept copying new files into a project without a word

- **Date:** 2026-12-26 · **Phase:** B05-T09 · **Type:** engineering (privacy, consent) · **Status:** fixed in the UI
- **Statement:** RFC-0002 §15 asks how to store data only while a project has no choice. Once its data is included, that choice also covers data opened later, so a plain Save (Ctrl+S) copied a newly opened file into the project and said "saved". A choice about one file was used as consent for another
- **The fix:** a plain Save asks, naming the new files, before it copies any of them for the first time. A new link or function is not asked about, but is named in the result: "It now links to: b.csv." The app core and the RFC are unchanged, because the UI sends the same `project_data_choice` as before
- **Evidence:** `f_301_*` in `apps/desktop/e2e/open-data.spec.ts` and `apps/desktop/test/open-data.test.ts`
- **Evidence level / confidence:** EV-C / Strong for the cause; whether one question per new file is too many is TODO(verify) with users
- **Affects:** B05-T09; RFC-0002 §15 (behaviour of the desktop app only)
- **Papers:** none

### F-302 · After a dataset is closed and the project reopened, a newly opened file can take the ID of another

- **Date:** 2026-12-26 · **Phase:** B05-T04 · **Type:** engineering (data integrity) · **Status:** fixed
- **Statement:**
  - **The cause.** `load_project` keeps each dataset's ID from the file but counts the next one from the number of datasets (`next_dataset`, `crates/sonarithm-app/src/app/projects.rs`). A project that holds only `d2`, because `d1` was closed, reopens with 2 as the next number, so the next file opened is `d2` as well.
  - **The effect.** `open_datasets` maps IDs to data, and the later file replaces the earlier: the project's spec plays the new file's data. A save writes both to `data/d2.parquet`, so the earlier data is lost.
  - **Reach.** It needs a gap in the IDs. Until now only a cancelled chart read left one; Close makes gaps common.
  - **A second way in.** The IDs a spec names count too. A project whose only file was closed had no datasets, so the next file opened became `d1`, and the spec played it in place of the closed one.
- **The fix:** the next number is above every number in use, in the IDs of the project's datasets (unavailable and unknown ones included), of those its specs read, and of its corrections. Numbers of 2^31 and more are not counted, so a crafted project cannot use up the 32-bit table IDs
- **Not fixed:** a project file that already holds two datasets with one ID is still opened. No released build can have written one
- **Evidence:** `f_302_*` in `crates/sonarithm-app/tests/project_ui.rs` and `src/app/projects.rs`. Another session built them on Windows: both tests in `project_ui.rs` fail without the fix and pass with it
- **Evidence level / confidence:** EV-C / Strong (reproduced by the tests, then fixed)
- **Affects:** B05-T04, B05-T09; RFC-0002 §15
- **Papers:** none

### F-303 · Closing a chart leaves its corrections in the project file, and Undo then claims to change it

- **Date:** 2026-12-26 · **Phase:** C02-T06 · **Type:** engineering (privacy, wrong announcement) · **Status:** fixed
- **Statement:**
  - **Corrections stay.** `dataset_close` removes the dataset but not its member `annotations/corrections-<id>.json` in `project.reserved`. For a chart that came with an opened project, the next save writes the corrections and the calibration again, though the chart is gone.
  - **Undo.** The history keeps the closed chart's corrections. `history_undo` finds no dataset for them, changes nothing, and still replies with the edit's label, so the UI says that a correction was undone.
- **The fix:** `dataset_close` removes the member and that dataset's edits from both the undo and the redo stack. Each edit holds the whole state before and after it, so the others stay right in their order
- **Evidence:** `f_303_*` in `crates/sonarithm-app/tests/corrections.rs` and `src/history.rs`. Another session built them on Windows: the tests in `corrections.rs` fail without their part of the fix and pass with it
- **Evidence level / confidence:** EV-C / Strong (reproduced by the tests, then fixed)
- **Affects:** C02-T06, B05-T09
- **Papers:** none

### F-304 · Choosing another output in Preferences paused the sound without a word

- **Date:** 2026-12-27 · **Phase:** B01-T08, B05 · **Type:** engineering (accessibility, silence without a reason) · **Status:** fixed in #552, checked in the real app
- **Statement:** when the output device disappears, the app core says "Audio device changed to …. Playback is paused." When a person chooses another output in Preferences, playback pauses too (HS-05), but nothing said so. HS-05 asks for an announcement. A blind user hears the sound end and the option's name, and has to guess whether the new output is broken.
- **Cause:** the two paths are separate. `Control::service` announces a change that the device reports; `Control::configure` closed the output and paused, and announced nothing. The page did not say it either.
- **The fix:** `configure` says "Audio output changed. Playback is paused.", once and politely, and only when it paused something. It names no device, because the new one opens only with the next sound and could still fail.
- **A second silence:** an output that was unplugged after the dialog opened could still be chosen in the list. The app core refuses it, and Preferences dropped the refusal, so the old output stayed and nothing said why. Preferences now shows the refusal under the select and has it said, politely and with speech off too: "Headphones is no longer available. The output device is still System default." The output leaves the list. For any other refusal it says only that it could not switch, because it does not know why. The app core's own message is not shown, because it holds the device's ID.
- **In the real app after the fix (B05, 2026-12-27, Windows debug build of 1a1e681a, by keyboard, reading the live region):** an output chosen by name and then the system's default each paused a playing sound and said "Audio output changed. Playback is paused." once. Play went on from the same place. With nothing playing, nothing was said ([worklog](../sdlc/worklog/2026-12-27-real-app-batch-552.md)).
- **Not checked:** the second silence was read in the code and reproduced in the mock host only, without a real device being unplugged.
- **Evidence:** `hs_05_choosing_an_output_while_it_plays_says_that_it_paused` in `crates/sonarithm-app/tests/scenarios.rs`; the four `f_304_…` browser tests in `apps/desktop/e2e/audio.spec.ts`, three of which fail with the old dialog and the fourth without the rule that only the last choice counts; in the real app (462ce430, 2026-12-27, by keyboard, reading the live region), an output chosen by name and then the system's default each paused a playing sound, and nothing was said in the 6 seconds after it or when the dialog closed; Play went on from the same place
- **Evidence level / confidence:** EV-C / Strong for the fault (seen twice in one run, one laptop); no screen reader was running
- **Affects:** HS-05, B01-T08, sound-design §12
- **Papers:** none

### F-305 · Parts of the window were drawn over open dialogs

- **Date:** 2026-12-27 · **Phase:** B05 (B01-T07, B04-T05 and F-239 code) · **Type:** engineering (accessibility, layout) · **Status:** fixed in the batch after #552
- **Statement:** a dialog has an opaque background over the whole window, but some parts of the window were drawn over it and hid its text and controls. In Preferences at 1280 x 720 px, the output level lay over the "Braille output" switch.
- **Where:** the line with the output level, in a wide Status region; the header of the data table and of the points, also at 640 x 480 px with 200 % text; and, in a window of medium width, an opened Project or Inspector side: with both open at 1000 px, about a third of Preferences was hidden. The header of the data table was also drawn over the opened Project side.
- **Who meets it:** people who see the screen, above all with a small window or large text. Clicks and the keyboard reached the covered control, because React Aria makes the page behind a dialog `inert`. A screen reader is not affected.
- **Cause:** each of these parts has a `z-index` of 1. The frame was no stacking context, so that number counted against the whole page, where a dialog has none. The table's number comes from React Aria and is not in our CSS.
- **The fix:** the frame and the table are stacking contexts of their own (`isolation: isolate`). A `z-index` inside them orders only what is inside them. No number was changed: the opened side still lies over the workspace, and the output level and the headers over what scrolls under them.
- **Checked and right before too:** the File menu and the list of a select in a dialog. Help opened over a dialog was covered by the output level in some runs. React Aria gives menus and lists a `z-index` of 100,000. The app uses no tooltips of its own. CodeMirror's numbers (up to 200 in the page) stay inside its scrolling part.
- **In the real app (B05, 2026-12-27, Windows debug build of 1a1e681a):** nothing lay over seven dialogs, Help over Preferences, the list of Theme, the File menu or an opened side, at 1280 x 720 px, 1000 px with both sides open, and 640 x 480 px with 200 % text; 49 of 49 checks ([worklog](../sdlc/worklog/2026-12-27-real-app-batch-552.md)).
- **Testing it:** `elementFromPoint` passes through what is `inert`, so by itself it names the dialog although the person sees something else. The tests lift `inert` while they look.
- **Evidence:** `apps/desktop/e2e/layers.spec.ts`, 12 tests in Chromium and WebKit; without the fix 10 of them fail in each, always the same ones. The other two hold what was right and must stay so
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** design-language §4.1 and §8, A11Y-05, B01-T07
- **Papers:** none

### F-306 · The question before a live stream is opened is not read by NVDA

- **Date:** 2026-12-28 · **Phase:** B06 (B06-T06 code) · **Type:** accessibility (screen reader), consent · **Status:** repaired in the next batch; the live stream's question, closing data and Save changes heard with NVDA in an agent's run (2026-12-28, 7734c84b), relinking checked by keyboard in the real app, not with NVDA; the other questions not
- **Statement:** "Connect to a live stream" first asks for the source, then shows in the same dialog what will be opened, with Cancel and Connect. NVDA said only "Cancel button" there. A listener isn't told what is about to be opened, nor that they are being asked.
- **Why it matters:** this is the consent step of ADR-0012. The safe answer, Cancel, has the focus, so nothing opens by a mere Enter. But whoever goes on to Connect agrees to something that they haven't heard.
- **Cause:** the question takes the form's place inside the open dialog. The dialog's title and the text change, but no dialog opens, and nothing ties the text to the button that gets the focus.
- **Why no test saw it:** the browser tests look for the text and the focus, and both are right.
- **The repair:** the question is an alert dialog of its own, a new element on the page, and its text describes it. `ModalDialog` has a `text` for what a dialog says before its controls, and a `step` that makes each step another dialog.
- **The other questions:** Save changes, close data, relink, discard recovered work, the choice about the data on Save, and "nothing to pick" had their text beside the dialog's title and tied to nothing. NVDA collects an alert dialog's text by itself (F-237), so "Save the changes?" was read. That is NVDA's own way, not something every screen reader does. All of them now have the text as their description. The second step of a chart image, "Calibrate …", was put in the first one's place too, and is a dialog of its own now.
- **Beside it:** when a connection fails, the focus goes back to the address, which is described by the reason, and not to the source.
- **Tests:** `f_306_*` in `e2e/dialogs.spec.ts` go through every dialog of that file: one that starts on a button, or asks, has no paragraph that describes neither it nor a control in it. In Chromium and WebKit, those of the repaired dialogs fail without the repair.
- **Evidence:** an agent's run with NVDA 2026.3.3 on a Windows debug build of 1df24a35 ([worklog](../sdlc/worklog/2026-12-28-nvda-run-six-screens.md)); `apps/desktop/src/streams/StreamConnectDialog.tsx`. Heard once
- **Evidence level / confidence:** EV-C / Strong: heard, and the code accounts for it
- **Affects:** ADR-0012, A11Y-25, B06-T06
- **Papers:** none

### F-307 · A submenu opened by itself over a resting mouse and took the focus from the keyboard

- **Date:** 2026-12-27 · **Phase:** B02 · **Type:** accessibility · **Status:** repaired in the next batch (2026-12-27), in the UI; seen in the real app (2026-12-28); not tried with a real mouse or with a screen reader
- **Statement:** With the File menu opened by a key, and the mouse at rest where "Open recent" appears, the submenu opened within a second and took the focus (found by B05 on the mock page, then reproduced in Chromium and WebKit). The browser says that the mouse enters an item also when the menu opens, or scrolls, under a mouse that rests. For an ordinary menu item and an option of a list, React Aria 3.54.0 moves the focus on such an "enter" only if the mouse is in use. For an item with a submenu it starts a timer of 200 ms without that check.
- **How long it took:** the submenu had the focus about 220 ms after the browser's "enter" in Chromium and about 260 ms in WebKit, where the "enter" itself comes about 200 ms after the menu opens (one trace each).
- **Also:** the same when a key scrolls the menu in a small window (320 × 256 px) and brings "Open recent" under the mouse. It is the only submenu in the app.
- **Not affected:** ordinary items of the File, Speed and query menus, and the options of a select (Theme in Preferences), in both browsers.
- **The fix:** the submenu's item hears of the mouse only once that has moved since the last key (`RealHoverItem`, through React Aria's own `render` option). A move opens the submenu as before, also within the item, and so does a click without a move. A click made by a screen reader counts as a key; that follows how React Aria recognizes such clicks and was not tried with one.
- **In the real app (B05, 2026-12-28, Windows debug build of 6435a720, nobody at the laptop):** the submenu stayed shut six of six times, at 1280 × 800 px and at 640 × 480 px with 200 % text, and the keys went on in the menu; a move opened it. Before the fix, on 1a1e681a, it had opened by itself three of three times at 1280 × 800 px. The mouse moves were sent to the page ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)).
- **Evidence:** `a11y_05_a_submenu_stays_shut_*` in `apps/desktop/e2e/menu-mouse.spec.ts`, which fail in both browsers without the fix; react-aria 3.54.0, `menu/useSubmenuTrigger` (`onHoverChange`), `menu/useMenuItem`, `listbox/useOption`. Numbers of the runs: [worklog](../sdlc/worklog/2026-12-27-resting-mouse.md)
- **Evidence level / confidence:** EV-C / Strong for Chromium and Playwright's WebKit on Windows
- **Affects:** A11Y-05; every item with a submenu
- **Papers:** none

### F-308 · When the focus goes to a whole region, NVDA reads all of it before the result of what was done

- **Date:** 2026-12-28 · **Phase:** B05 (B01-T07 code) · **Type:** accessibility (screen reader) · **Status:** repaired in the next batch; heard with NVDA in an agent's run (2026-12-28, 7734c84b): 143 and 147 characters before the result, where it had been 601 and 467
- **Statement:** the app starts with the focus on the Project region itself. A dialog opened from there gives the focus back to it, and NVDA then reads the region from its heading to the width of its splitter, "264 pixels". Only then comes "days.csv opened: 60 rows. …" or "Ready to play: …".
- **How much:** NVDA had 601 characters before the message when the first file was opened, where the region was read twice, 433 when the second was, 467 after "Make the sound" and 312 after Connect. It grows with each open file.
- **What a listener meets:** the answer comes last, and a key pressed meanwhile stops NVDA, so the answer can be missed. It stays in the Announcements list.
- **Not known:** how long this takes at a person's own speech rate, and whether NVDA's users mind it. Other screen readers were not tried.
- **The repair:** when the region has nothing to use yet, the focus lands on the project's name instead of the region. F6 goes to the first control once there is one. Where the focus is lost and nothing better is left, it goes to the workspace's tab, not to the whole workspace.
- **What stays:** a screen reader says where the focus is before a polite message, so the project's name still comes first.
- **Test:** `f_308_the_focus_is_on_the_projects_name_not_on_the_whole_region` in `e2e/workspace.spec.ts`, which fails in Chromium and WebKit without the repair.
- **Evidence:** as F-306 ([worklog](../sdlc/worklog/2026-12-28-nvda-run-six-screens.md)); `apps/desktop/src/app/frame/Frame.tsx`
- **Evidence level / confidence:** EV-C / Strong for what NVDA was given to say, Weak for how much it disturbs
- **Affects:** 09 "Focus on start", KB-05, A11Y-17
- **Papers:** none

### F-309 · Smaller faults in what NVDA says, from the first run through the Inspector, the export, Find and "Choose what to hear"

- **Date:** 2026-12-28 · **Phase:** B05, B01, C03 · **Type:** accessibility (screen reader) · **Status:** repaired in the next batch and heard with NVDA in an agent's run (2026-12-28, 7734c84b), but for the start of an export, which NVDA still reads wrongly (F-390), Play, which stays, and the space in the list of open data, which was not read
- **Medium:**
  - **Export, the chosen file:** its name is shown beside "Choose file…" but not said, and the text isn't tied to the button. The driver answered in place of the system's dialog; after the real one, NVDA may read the button again, but still without the name. *Repair:* the text describes the button.
  - **Find in the table:** the first match was read as "12, row 28", and the same cell later as "row 13", which is right. *Cause:* React Aria's table gives the elements of rows that have gone to those that come, and puts them in order 300 ms after the last scroll. In that time, row 13 can come after rows 18 to 22 in the page. In Chromium, a row's number is never less than that of the row before it, whatever its `aria-rowindex` says. A page with the rows in that order gives "row 28" in Chromium's own tree for screen readers. So every jump, and every step up past the first row shown, could name a wrong row. *Repair:* while the rows are out of order, the table tells the right order with `aria-owns`; the same page then gives row 13.
- **Low:**
  - **Export, the start:** the focus goes to the progress bar before the export begins, so NVDA reads the old state: "Not started", or "100%" of the export before. *Repair:* the export starts and the focus moves in one step, so the bar shows the new state.
  - **"Make the sound" for the first time:** "This replaces the project's spec" is read although there was none. The button's description changes once the new spec is there, while the dialog closes. *Repair:* it keeps what it said when the choice was shown.
  - **The warning sign** before an error comes from `content` in the style sheets of the fields, "New function…" and "Choose what to hear". NVDA was given it as text in the last of them. *Repair:* `content` with an empty text for screen readers.
  - **"days.csv60 rows":** the name and the count of an open file have no space between them. *Repair:* two paragraphs.
  - **Mode in the Inspector:** the sentence about the chosen mode is read three times. *Repair:* a radio group's description belongs to its radios, and no longer to the group as well.
- **Play stays as it is:** nothing was said after Enter on Play. On the mock page the button is called "Pause" in Chromium's tree while it plays, so the name is right. But Chromium reports a changed text there and no changed name, and NVDA has nothing to read. 08 §4 said that NVDA reads it. The sound itself is the answer. The run didn't record whether it played in that step.
- **Tests:** `f_309_*` in `e2e/export.spec.ts`, `quick.spec.ts` and `table-find.spec.ts`, and changed tests for the list, the sign and the mode. Each fails in Chromium and WebKit without its repair.
- **Evidence:** as F-306 ([worklog](../sdlc/worklog/2026-12-28-nvda-run-six-screens.md)); `ExportDialog.tsx`, `OpenData.tsx`, `quick.module.css`
- **Evidence level / confidence:** EV-C / Moderate: each heard once, or a few times. Strong for the row's number: seen in Chromium's tree, with and without the repair
- **Affects:** A11Y-03, A11Y-17, A11Y-25, F-237, F-238, F-247
- **Papers:** none

### F-320 · In smooth data `outliers` calls ordinary values outliers, thousands an hour in a live stream, and misses a second spike

- **Date:** 2026-12-27 · **Phase:** C05 (affects C05-T02, B06) · **Type:** engineering (detector design, false alarms) · **Status:** fixed in the next batch (2026-12-27): a new scale in the detector and a stricter alarm (ADR-0031, amendment 2026-12-27); replayed in the real app
- **Statement:** in a live wave (50 ± 20, period 10 s, 5 rows a second) an alarm named an ordinary value of 69.44 from 26 s earlier. On the recorded 323 rows, with windows of 30 s, the detector finds an outlier in 153 of 204 windows and names 81 rows, though only two are spikes. The second spike is not found until 8 rows after it came.
- **Cause:** where data rise or fall steadily, the median of a window is the value in its middle, so the residual is exactly 0. When just under half of the residuals are 0, their MAD is almost 0 (0.13 here) and every bend of the curve is an outlier. When half or more are 0, the MAD is 0, the rule of F-208 applies, and two equal spikes hide each other. A sliding window goes from one to the other and back. Pearson et al. (2016) describe the first half as the "implosion" of this filter's scale.
- **How often:** on one window a second, for data without any outlier, ordinary values named per hour: 3,954 in a wave of 20 with a period of 10 s and noise 1; 5,695 with 20 s; 7,842 on a ramp of 1 a row with noise 1; 162 in plain noise.
- **The fix:** the scale is the larger of the MAD and the usual smaller step to a neighbour, and a value must be far from the medians of 21 and of 9 rows. On the recorded rows only the two spikes are named, both within 3 rows. An alarm needs a robust z-score of 5. The numbers, what it costs and the known limits are in ADR-0031.
- **In the real app (B05, 2026-12-27, Windows debug build of 462ce430, RAW output, nobody at the laptop):** the recorded wave as one continuous sound, with its two spikes. Two alarms were said and logged, both for a spike, 4.1 s after each came (the sound runs about 2 s behind the data), and no other. One replay of a made sensor; without a screen reader.
- **A first version was worse:** it also refused alarms for rows that an earlier window had judged, and took up to 4 neighbours on still data as one event. A review showed that the first lost true alarms (a sensor without a value in every row; a second spike on a still line) and the second made strong alarms of 20.0 to 20.1. It also missed spikes among 5 to 12 values and named the restarts of plain counters. Both rules are gone, and each case is a test.
- **What it leaves:** counters with very uneven steps give false alarms where they start again (steps from 0 to 10: 154 an hour, none before), and so do bursts after stillness (1,143 an hour). In the two seismograms of the gallery the detector would name 28 of 72,000 and 31 of 12,000 samples, none before; all are where the first waves arrive after quieter ground. No published spec uses it there.
- **Near the ends of a window** (150 rows, 200 seeds): a spike of 6 standard deviations in the second row is found in 91 % and in the last but one in 92 % (95 % and 95 % before), one of 20 on a wave of 20 with noise 1 everywhere in 100 % (62 to 75 % before). The first and the last row are never judged.
- **Evidence:** tests `f_320_…` in `sonarithm-echometric` (with the recorded rows), `sonarithm` and `sonarithm-app` (a live wave with two spikes, 22 s); the Rust detector at 2b07c571 on the recorded rows; made series of two hours each at 5 rows a second. R. K. Pearson, Y. Neuvo, J. Astola & M. Gabbouj (2016), "Generalized Hampel filters", *EURASIP Journal on Advances in Signal Processing*, [doi:10.1186/s13634-016-0383-6](https://doi.org/10.1186/s13634-016-0383-6) (only extracts from a web search were read, not the paper; TODO(verify) before it is cited in ADR-0031).
- **Evidence level / confidence:** EV-C / Strong for the cause; the rates are from made series
- **Affects:** `detect/outliers.rs`, `sonarithm-sonotrace` (`monitor.rs`), live alarms, ADR-0031, RFC-0009, keyboard §9.1, F-205, F-208
- **Papers:** none

### F-321 · A rounding error made the player refuse live windows, and the sound stood still for seconds

- **Date:** 2026-12-27 · **Phase:** C05 (affects B06-T07) · **Type:** engineering (live playback) · **Status:** fixed in the next batch (2026-12-27); one replay in the real app without a standstill
- **Statement:** in a live wave played as a glide, six windows in a row were refused with "the event ends after the Score duration". Playback came to the end of the last window it had and stood still for 4.2 s, in debug and release builds alike. It happened without any spike or alarm.
- **Cause:** `Score::offset` moves a window's Score to its place on the stream's timeline. A note that ends exactly with the Score has its end computed as start plus length, and after the move that sum can be one rounding step larger than the moved duration. In a test, 43 of 8,000 moved Scores broke the rule that way. Which windows are hit depends on the times in the data, so it can look like a random pause.
- **The fix:** after the move the Score is at least as long as its last note.
- **In the real app (B05, 2026-12-27, 462ce430):** in the replay of F-320 the position moved 87.6 s in 87.6 s, and in every one of 1,982 frames of the meter, at most 59 ms apart. Which windows were hit depended on the times in the data, so one replay is weak evidence; the unit test holds the cause.
- **Found by:** the live test of F-320, whose second alarm was logged and not spoken, because the pause had made the first one late. The app reports a window that cannot be planned in the transport's state; that this is said was not checked.
- **Evidence:** `f_321_an_offset_score_ends_with_its_last_note` in `sonarithm-core`; `f_320_a_live_wave_with_two_spikes_has_two_alarms` in `sonarithm-app`
- **Evidence level / confidence:** EV-C / Strong (reproduced, then fixed)
- **Affects:** `sonarithm-core` (`Score::offset`), B06-T07
- **Papers:** none

### F-330 · A value beyond the calendar or beyond 64 signed bits is shown as missing, and such a date stops the sound or the speech

- **Date:** 2026-12-27 · **Phase:** Maintenance (affects A04, B03, B04) · **Type:** engineering (data, accessibility) · **Status:** in repair (B04-T09): done for dates in sound and speech and for the table, its search and the plot; lengths of time and infinite values in speech are open
- **Statement:** The data layer has no text for a date or a timestamp outside the years -9999 to 9999, and no value in a page for an unsigned integer above 9,223,372,036,854,775,807. Both are there, and both are shown as missing. AUDAXIS has no words for a date after the year 9999 either. What happens then depends on where the value is used:

| Where | What happens |
|---|---|
| Data table | The cell says "no value". The search does not find it, and finds it as a missing one |
| Sound, such a date in the time field, spoken legend on (the default) | The spec does not compile: `SNR-COMP-020`, "the spoken legend cannot be composed: 10000-01-01 is not a valid date." Nothing of the data can be heard |
| Chart explorer, the same with the legend off | The sound plays. On such a point nothing is announced, "where am I" says nothing, and the braille line is empty. `nav.rs` drops the error of the composer |
| Sound and explorer, such an integer | Right: "9,223,372,036,854,780,000", rounded as every number of that size |

- **Who meets it:** people with files whose columns have types, such as Parquet and Arrow. Dates written as text, as in CSV, are only read with a year of four digits. 9999-12-31, the usual "no end", is inside and is right (F-289).
- **Why it matters:** "no value" for a value that is there is a wrong statement about the data. A point without any speech is worse for a blind user than an error, because nothing says that something is wrong.
- **Proposal:** never "missing" and never silence for a value that is there. Beyond the calendar, show and say the number with its unit since 1970, or the year alone; for large integers, carry them to the page as text. An announcement that cannot be composed says so. The IPC has no unsigned 64-bit column (ADR-0017 §6), so the integers may need an addition there.
- **Evidence:** a Parquet file with values on both sides of each limit, opened in the app core at ff7761f0 (Windows): `table_page`, `compile`, `cursor_set`, `nav_move` and `nav_where`. The search was read from the code. Not tried in the desktop window or with a screen reader. Dates before the year -9999 were not tried in sound or speech.
- **Wider than first seen (2026-12-28):** in the table, decimals, times of day, categories stored as numbers or dates, lists, nested records and raw bytes are "no value" in every row. Decimals of up to 38 digits are the serious case: they are common in files from databases, and they can be heard and are said right in the explorer. For lengths of time and infinite values the table is right, and the explorer says "no value". In a probe file, the search for "no value" found 66 cells, and 18 of them have none. The same in v0.4.0 (1de1ff1a) and in the branches joined after it (d0d789d5): one Parquet file written by our own code, in the app core.
- **Descriptions (2026-12-28):** since C05-T05, one date outside the years -9999 to 9999 replaced the whole text of `describe` with the error message. Never released: v0.4.0 has the older descriptions, which name no dates.
- **The repair of dates and speech:** one function in `sonarithm-i18n` writes every day a column can hold; ICU's own check stops at the year 9999, but its calendar goes to 999,999, and beyond that the year is written apart. What still has no text says so: `nav_move`, `nav_where`, `nav_query`, `cursor_set`, the pause, the braille line, the list of insights and a live alarm dropped the error before.
- **The repair of the table:** a cell is empty only where its row has no value. Large integers and decimals go to the page as text with all their digits, and lists, records and raw bytes are named ("list, not shown"). Both are new column types of the binary views (ADR-0017 §6, header version 3). Test: `f_330_only_a_row_without_a_value_is_missing`, one column of each type.
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 03 §7, 08 §4, ADR-0017, A11Y-08, A11Y-10, FR-046
- **Papers:** none

### F-331 · Live MIDI output keeps the loudness and position of a glide where they began

- **Date:** 2026-12-28 · **Phase:** C04 (affects C04-T06) · **Type:** engineering (live output) · **Status:** resolved on 2027-01-01 (C04-T12, part 2): volume and pan are sent at each point where their 14-bit value changed; the equal-loudness correction still does not reach MIDI
- **Statement:** `sonarithm play --midi-out` sends the gain and pan of a glide only when it starts a note. At a glide's further points inside ±2 semitones it sends the pitch bend alone. A change of loudness or position along the glide is therefore not sent, until the glide moves past ±2 semitones and its note starts again: then both jump to where the data are.
- **Who meets it:** a glide track with loudness or pan mapped to data, on live MIDI. A steady gain is touched too: the player adds the equal-loudness compensation in its render plan, not in the Score, so it never reaches MIDI at all.
- **Not touched:** OSC, which sends pitch, gain, pan and brightness at every point; the built-in presets; SoundFont glides (C04-T11).
- **Proposal:** send channel volume (CC 7 and 39) and pan (CC 10 and 42) with the bend, when they changed.
- **Evidence:** read from `midi_schedule` in `crates/engines/sonarithm-axonote/src/live.rs` (`Step::Move`) at becfb2c1. Shown on 2027-01-01 by `f_331_loudness_and_position_follow_a_glide`, which fails on the code before: a point at −12 dB still sounded at 0 dB
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 07 AXONOTE, C04-T06, SDR-10
- **Papers:** none

### F-322 · Two repairs of `changepoints` for spikes each lost real steps in exact data, so PELT stays as it is

- **Date:** 2026-12-27 · **Phase:** C05 (affects C05-T03) · **Type:** engineering (detector design, negative result) · **Status:** open: the detector is unchanged and F-264 remains
- **Statement:** a single large spike still gives false change points (F-264). Two ways to repair that were built and measured. Both nearly end the false changes, and both lost real steps that PELT finds in data without noise. The rule was that no such step may be lost, so neither was taken.
- **First way, a bounded cost in the search itself** (F-318, after Fearnhead & Rigaill 2019):
  - **Where it failed:** the slope of the trend was then chosen by the bounded cost, and a tilted line through an exact staircase costs less than its levels. The levels 10, 20, 30 and 40 for 12 values each had no change at all. Each of three repairs failed in another shape.
- **Second way, a second look at PELT's changes with the bounded cost.** When a spike is large, PELT also runs without it, and the result that explains the values better is kept.
  - **What it gains:** one spike of 12 standard deviations among 100 values gives a false change in 6 % of series (PELT 95 %, noise alone 8 to 9 %). A step with a spike within 4 values of it is found at its place in 94 to 97 % (PELT 0 to 94 %). Real steps in normal or rounded noise without spikes are missed at most 1.1 points more often.
  - **Exact levels:** in 35,900 made staircases (level ones in whole numbers and tenths, and on a ramp of 1 a row) it finds just what PELT finds.
  - **Where it failed:** staircases on a ramp whose slope has no exact binary form. `round(-3 + 1.1·i + 5 (from row 15) - 8 (from row 54), 1)` for 66 rows has changes at 15 and 54; PELT finds both, the second look only 54. The same numbers times 10 are found. In 600 made series with slopes of 0.7, 1.1 and 1/3 and levels of 10 to 39 rows it lost 24 of 1,755 true changes; with a slope of 0.5 none of 591.
  - **Cause (read in the code):** steps of 1.1 differ from each other by rounding errors. Their MAD is then about 1e-15 and not 0, the rounding counts as noise, every value is far beyond 3 of such deviations, and no change is worth its penalty.
- **Not tried, by the stop rule:** taking departures of a few rounding steps for 0, as `outliers` does. That would also change the noise that PELT itself uses.
- **Also seen, in PELT as it is today:**
  - **On such ramps it names as many false changes as true ones:** 2,196 beside 1,755 true ones in the 600 series.
  - **A spike in the first or the last row** gives a false change in 97 to 100 % of series, with a shift of 0 in exact data. The second look does not always help there either.
- **For another attempt:**
  - Tests need decimal slopes, spikes in the end rows, and two equal spikes in exact levels. The second look could take out the true change there and keep the false ones.
  - PELT keeps exact staircases partly by accident: after a slope is taken off, what is left is rounding noise, and that makes every other slope dear.
- **Evidence:** branch `changepoints-spikes-unfinished` (e130e034; not merged, its texts are wrong about decimal ramps) with tests and prototypes; two independent reviews; release builds on HW-01, mostly 300 to 600 seeds a row
- **Evidence level / confidence:** EV-C / Strong for the failures (reproduced); all data are made, none are real level shifts
- **Affects:** `detect/changepoints.rs` (unchanged), F-261, F-264, F-318
- **Papers:** none

### F-323 · With few samples, the cue for an off-screen or undefined span sounds up to one row late, even after the span is over

- **Date:** 2026-12-27 · **Phase:** C03 (affects C03-T04) · **Type:** engineering (function cues, timing) · **Status:** open, not repaired
- **Statement:** a function's table has a row of its own at each pole, hole, zero, extremum and inflection, so their cues sound at their x. The start of a span above or below the pitch window, or of an undefined span, gets no row. Its cue sounds at the first row at or after the start, which is up to one row late. If the span is shorter than the distance of two rows, the cue can come after its end.
- **Measured** (x from 0 to 8, 8 s, so x is also the time in seconds):

| Function and window | Span | Samples | Cue at | Late by |
|---|---|---|---|---|
| `2*sin(x) + sqrt(7 - x)/10 + 0.02/(x - 5.5)`, −1.5 to 1.5 | above the window from 5.500 to 5.507 | 33 | 5.750, when it was back inside | 0.250 s |
| `x^2/10`, −1 to 2 | above the window from 4.472 | 10 | 5.333 | 0.861 s |
| the same | the same | 100 | 4.525 | 0.053 s |
| the same | the same | 1,000 | 4.477 | 0.004 s |
| `sin(x) + sqrt(5.05 - x)`, no window | undefined from 5.05 | 33 | 5.250 | 0.200 s |
| the same | the same | 1,000 | 5.053 | 0.003 s |

- **How a listener can meet it:** "New function…" in the app takes 2 to 100,000 samples, in steps of 1, and starts with 1,000; the command line has the same default. A sound of 8 s is late by at most 8 / (samples - 1) seconds: 8 ms at 1,000, 81 ms at 100, 0.25 s at 33, 0.89 s at 10.
  - **Undefined spans:** any function with one, opened with few samples. Nothing else is needed.
  - **Off-screen spans:** only with a pitch `scale.domain`, which neither Quick spec nor the Inspector writes. It takes a spec edited by hand.
  - A slower or longer sound makes the delay longer in proportion.
- **What it means:** the text list of critical points gives the right x; only the sound is late. In the first case the listener hears "off screen" while the function is back in the window, and the list names another row (27) than the cue (28).
- **A repair would be:** take the time of such a cue from the start of the span and not from its row. `time_at` in `cues.rs` already interpolates between rows; the annotation holds only rows, so the x has to be passed along. The cue's `src` stays a row, best the one that the list names. No row is added, so tables and data fingerprints stay as they are. Scores with such cues change: the snapshots of function cues and the golden case `function-cues` (0.796 and 4.199 s in place of 0.8 and 4.2 s) would need an update with this reason.
- **Evidence:** a throwaway test through the facade at abc28545 (four functions, 10 to 1,000 samples), not kept; `row_from` in `sonarithm-curvasona/src/lib.rs` and `cues` in `cues.rs`. The golden case `function-cues` has its window edges just before a row for this reason. Not tried in the real app
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** A11Y-28, RFC-0007 §2, ADR-0029, C03-T04
- **Papers:** none

### F-324 · Nobody could reach an audification of hourly data in the app without writing the spec by hand

- **Date:** 2026-12-27 · **Phase:** C03, B05 (affects C03-T08c) · **Type:** engineering (integration gap, usability, accessibility) · **Status:** fixed in the UI, the compiler and AUDAXIS; seen in the real app (2026-12-28)
- **Statement:** F-258 made the audification of hourly data work and called it fixed. In the app nobody could get to it:
  - **"Make the sound"** plays one note for each row, 3 a second. Ten years of hours (87,672 rows) would last 8.1 hours, over the compiler's 6, so it was refused; 64,800 rows are the most that work. The reason read "Compilation stopped: the Score would last longer than 21600 s. Shorten the data or the pace, or raise the budget." The dialog has no pace, and nobody can raise a budget in the app.
  - **The audification calculator** gave the right k and length, but its one button, Apply, was disabled: the spec had to have an audification track, and nothing in the app made one.
  - **The Inspector** offered "Audification" as a mark. After "Make the sound" of a smaller file it always failed, because the track kept its pitch channel (`SNR-SPEC-022`).
  - **What was left** was a spec typed by hand with the dataset's internal ID, which only an error message shows.
- **False words besides:** every audification had the warning that the reference tone was left out because the track "has fewer than two different values" (`SNR-ENG-105`), and one about ticks (`SNR-ENG-106`).
- **How it was found:** B05's run in the real app (1a1e681a) stopped at "Make the sound" with this file, twice. The app core was then asked with the page's own requests.
- **Why no test saw it:** the tests of F-258 began at a spec with an audification track, in Rust and in the browser. The mock host took a pitch channel on such a track, which the app core refuses. This is F-291 again: each part was tested, the way to it was not.
- **The fix:**
  - **"Make an audification"** in the calculator, while the spec has none of the shown data: one undoable edit, compiled, with the k that is shown. Before it is pressed it says that it replaces a spec, changes the mode or ends the listening.
  - **The message** says how long the sound would be. The dialog adds what can be done from there, with the length of the audification; the spec editor adds "Use less data or a faster pace."
  - **Another mark** removes what it cannot take in the same edit, and says so.
  - **Apply** compiles, so that "now plays at speed-up k …" is true (F-291, point 2).
  - **The two warnings** are not given for an audification with the default context. A spec that asks for ticks or a reference tone gets the true reason.
- **In the real app (B05, 2026-12-28, Windows debug build of 6435a720, nobody at the laptop):** ten years of hours by keyboard alone, from the refused "Make the sound" to Play. The 10.959 s played to the end, and Undo took the spec back. A spec that is replaced, another k and the mark work too ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)).
- **Evidence:** `crates/sonarithm-app/tests/audify_reach.rs`; `apps/desktop/e2e/audify.spec.ts`, by keyboard alone from the opened file to Play, in Chromium and WebKit, and `inspector.spec.ts`; each new test fails without its repair. The browser tests run on the mock host, which reads no file and now refuses what the app core refuses here
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** C03-T08c, SDR-31, FR-061, F-258, F-291, NFR-12
- **Papers:** none

### F-325 · "New function…" rounded typed numbers to three decimals without a word

- **Date:** 2026-12-28 · **Phase:** C03 (C03-T08) · **Type:** engineering (input, wrong data) · **Status:** fixed in "New function…"; the app's other number fields are F-351
- **Statement:** From x and To x kept three decimals of what was typed. 3.14159 became 3.142, and 0.0001 became 0, so a function was sampled over another range than the one that was meant. The field showed the rounded number once it was left, and nothing said that it had changed.
- **Cause:** React Aria's number field formats what was typed, reads that text back and keeps the result. Its format has at most three decimals unless it is told otherwise.
- **How it was found:** by reading React Aria's code before a field for the step was added, where 0.0005 would have become 0.001.
- **The fix:** every field for a real number in the dialog (the range, the step and the values of names) has a format with 15 significant digits.
- **In the real app (B05, 2026-12-28, Windows debug build of 6435a720, nobody at the laptop):** a range to 3.14159, a step of 0.0005137 and the values 0.00025 and -3 reach the app core as typed, also after the project was saved and opened ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)).
- **Evidence:** `commit` in React Aria's `useNumberFieldState`; `c03_t08_the_range_is_divided_by_a_step_instead_of_a_number_of_samples` and `c03_t08_names_in_an_expression_get_values_by_keyboard_alone` in `apps/desktop/e2e/function.spec.ts`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** C03-T08, NFR-12
- **Papers:** none

### F-326 · A typed speed-up k was used for the next file too

- **Date:** 2026-12-28 · **Phase:** C03 (C03-T08c) · **Type:** engineering (wrong setting, usability) · **Status:** fixed; seen in the real app
- **Statement:** The audification calculator kept one k for everything it showed. With k typed for ten years of hours, the file of ten years of days got it instead of its own 691,200,000: its audification lasted 11 s instead of 0.457 s and reached only 167 Hz.
- **How it was found:** B05's walk in the real app.
- **Why no test saw it:** each test opened one file.
- **The fix:** each dataset has its own k, and a readout is shown only for the dataset it is of. A typed k is there again when its data is shown again, until the project is closed. The field then says that the listener set it. There is no field for a highest frequency or a time field.
- **In the real app (B05, 2026-12-28, Windows debug build of 1df24a35, nobody at the laptop):** 57,600,000 typed for ten years of hours: the days opened after it had their own 691,200,000 and made 0.457 s, the hours shown again had the typed k, and the emptied field the app's own ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)).
- **Evidence:** `apps/desktop/src/function/AudifyCalculator.tsx`; `f_326_a_typed_speed_up_belongs_to_the_data_that_it_was_typed_for` in `apps/desktop/e2e/audify.spec.ts`, in Chromium and WebKit on the mock host. With the old calculator it fails: the second file shows 7,200,000 in place of its own 400
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** C03-T08c, SDR-31, F-324
- **Papers:** none

### F-327 · The sound of another file started where the one before had been paused

- **Date:** 2026-12-28 · **Phase:** B01, B05 · **Type:** engineering (missing sound without a word, accessibility) · **Status:** fixed; seen in the real app. Two related points are open, below
- **Statement:** A load kept the playhead's position and only limited it to the length of the new Score. Paused at 9.61 s of one file, the sound of the next one stood at 9.61 s too, and Play left out all before it. Nothing said so. This held for every way to a new sound. Only a project that is opened started at 0, because opening it unloads the sound first.
- **How it was found:** B05's walk in the real app: a sound of 10.959 s played for 8.7 s. A test then confirmed it from what the engine had played: paused at 1.0 s of a file of ten values, five a second, the first five of the next file's ten were never played. "Make the sound", a function, an undo to the first file and a sound that was playing gave the same.
- **The fix:** the app core remembers which data its Score is of, by the source in the spec. The sound of other data starts at 0, stopped and without a loop; the speed stays, since it is the listener's. An edit on the same data keeps the place, because one listens, changes something and goes on listening. A loop over the whole sound then covers the whole new one; it kept its old seconds before, so only the first part of a longer sound was repeated. A loop around a part keeps its seconds.
- **Open, for a decision:** an edit on the same data keeps the seconds, not the place in the data. After another speed-up k or pace, or after "Make an audification" from notes of the same file, the same second is another row. What "the same place" is there has not been decided.
- **In the real app (B05, 2026-12-28, Windows debug build of 1df24a35, nobody at the laptop):** the sound of another file stood at 0, stopped, after a pause and also when the file before was playing. Play began there and played all of it, 9.9 s. Another k for the same data kept the place, 2.18 s ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)).
- **Evidence:** `crates/sonarithm-app/src/app/place_tests.rs`, on the silent device: with the old rule for the place, the loop and the filters, seven of its eleven tests fail; `f_327_another_files_audification_stands_at_its_beginning` in `apps/desktop/e2e/audify.spec.ts`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** ADR-0017 §2, A11Y-15, B05-T09, C01-T13, C03-T08c, NFR-12
- **Papers:** none

### F-328 · A series that was taken out stayed out in another file's sound

- **Date:** 2026-12-28 · **Phase:** B03 (B03-T09) · **Type:** engineering (missing sound without a word, accessibility) · **Status:** fixed; seen in the real app
- **Statement:** The explorer's filters go over to a new Score by the name of the track, so that an edit keeps them. They did so for other data too. Names such as `audification` come back with every file, so a file could be heard with a series missing that nobody had taken out.
- **How it was found:** by reading what else a load keeps, while F-327 was repaired.
- **The fix:** filters go over only to a Score of the same data. "Listen live" had this rule already. A filter is not remembered for when its file is heard again.
- **In the real app (B05, 2026-12-28, Windows debug build of 1df24a35, nobody at the laptop):** with one of two series taken out in the explorer, the next file, with tracks of the same names, was played with nothing taken out ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)).
- **Evidence:** `f_328_a_series_that_was_taken_out_is_heard_again_in_another_files_sound` in `crates/sonarithm-app/src/app/place_tests.rs`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** B03-T09, ADR-0017 "Filters and playback", NFR-12
- **Papers:** none

### F-329 · The focus went to the main region or to the page when the button that had it went away

- **Date:** 2026-12-28 · **Phase:** B05, C03 (C03-T08c) · **Type:** accessibility (keyboard, screen reader) · **Status:** fixed; seen in the real app; heard once with NVDA
- **Statement:** Two ways to lose the place in the audification calculator, one of them in "Choose what to hear" too:
  - **After "Make an audification" or "Make the sound"** the focus belongs on Play. When another button of the transport toolbar had been used before, it went to the main region. React Aria's toolbar gives a focus from outside to the control that had it last, so Play passed it on; the app then took Play for unavailable.
  - **"Apply k" goes away** when another file is opened or the audification is undone. The focus fell to the page.
- **How it was found:** the browser test of F-327 opened a second file from "Apply k", and used the toolbar before.
- **Why no test saw it:** the tests of F-324 and of "Choose what to hear" made one sound in a fresh window.
- **The fix:** the app focuses Play a second time, which the toolbar leaves alone. When the calculator's button goes away, the focus goes to the one in its place, or to the calculator's heading when there is none. A focus that is elsewhere is left alone.
- **Beside it:** the repair of F-326 takes the button away for the moment until the new file's readout is there, so the focus would have been lost from "Make an audification" too. The same fix covers it.
- **In the real app (B05, 2026-12-28, Windows debug build of 1df24a35, nobody at the laptop):** after "Make an audification" the focus was on Play, though Loop had been used last; it touches Loop on the way. "Apply k" went away by Undo and by another file, and the focus went to "Make an audification". "Make the sound" from the Inspector's button, which goes away, led to Play four of four times, two of them with Loop used last ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)).
- **With NVDA (an agent's run, the same build):** after "Make an audification", with Loop used last, NVDA said the result and "Play button", and not Loop. Once ([worklog](../sdlc/worklog/2026-12-28-nvda-run-six-screens.md)).
- **Evidence:** `apps/desktop/src/project/focus.ts` (`focusOn`), `AudifyCalculator.tsx`; the tests `f_329_…` in `e2e/audify.spec.ts` and `e2e/quick.spec.ts`, in Chromium and WebKit on the mock host. Without the second try the two tests about Play fail; without the watch in the calculator the two about its button do
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** KB-05, A11Y-05, F-291, F-324, F-326
- **Papers:** none

### F-351 · Number fields rounded what was typed to three decimals, and wrote the rounded number into the data

- **Date:** 2026-12-28 · **Phase:** C02-T10, C02-T11, B03, B05, B06, C03 (screens) · **Type:** engineering (data integrity, accessibility) · **Status:** fixed in the UI; partly seen in the real app (2026-12-28)
- **Statement:** React Aria's number field writes back the number it can show, and shows three decimals unless it is told otherwise. In our fields 0.0001234 became 0 on Enter or on leaving the field, and the app then used the 0. No message said that a value had been changed.
- **Where it changed data:** the value of an anchor when a chart image is calibrated, which every value read from that chart depends on; a corrected and an added point of a chart; "Find a value" and "Go to an x value", which then looked for another number; the speed-up k of an audification. "Listen live" kept 12 decimals and lost only smaller numbers. "New function…" was found first, by the CURVASONA session, and is repaired on its own branch.
- **Two more ways to the same fault,** found while it was repaired:
  - **A field that nobody typed in:** going through it with Tab was enough. A value with more decimals than the field shows was replaced by what it showed.
  - **Exponents:** the field dropped the letter of a typed `1.5e-7` and kept 1.57; `1e-5` became 15. The same text pasted was read rightly.
- **Beside the fields:** the correction view, the calibration, the Inspector and the audification calculator also wrote small numbers as 0 in what they show and say. The Inspector's own field (`UnitNumberField`) kept what was typed. It showed 0 for a value under 0.0005, and a prefix left noise (0.3 ms was kept as 0.00029999999999999997 s).
- **The fix,** once in our `NumberField` for all its uses: it shows every digit of the number, so what it writes back is the same number, in every locale and at every size; a field of plain numbers without steps takes an exponent. Fields with steps (a pixel, a row, a latency, braille cells) still keep multiples of the step, and show it. What the app says of a typed number is the whole number up to ten digits; a longer one is rounded, but never to 0.
- **Not changed:** the data table still shows six decimals, so a value under 0.0000005 stands there as 0. It is a display only; the data keeps its value.
- **In the real app (B05, 2026-12-28, Windows debug build of 6435a720, nobody at the laptop):** 0.0001, 1e-5 and 0.0001234 as corrected points of a chart and 2.5e-6 as an added one are kept, shown and said as typed; fields that nobody typed in change nothing ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)). The calibration, "Find a value" and "Go to an x value" were not tried there.
- **Why no test saw it:** every test typed whole numbers.
- **Evidence:** `packages/ui/src/components/exact-number.ts`, `Fields.tsx` (`everyDigit`, `TakesExponents`), `apps/desktop/src/number-text.ts`; `e2e/number-fields.spec.ts` and the stories `NumberKeptAsTyped`, `NumberLeftAlone` and `NumberInGerman`. With the old field the three browser tests and the three stories fail (0 in place of 0.0001234, of 0.00012 and of 0.00042). With the new one the stories pass in the four themes, and the affected browser tests in Chromium (212) and WebKit (210), on Windows with the mock host
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** FR-007, C02-T10, C02-T11, C03-T08, AGENTS rule 7
- **Papers:** none

### F-352 · A control that had only just got the focus went out of view when the text or the window changed size

- **Date:** 2026-12-28 · **Phase:** B02-T06 (repair of F-249) · **Type:** accessibility · **Status:** fixed
- **Statement:** The watch that keeps the focused control in view (F-249) learns what is in view from an `IntersectionObserver`. Until its first answer it took a new control for one that was out of view, and ignored a change of size. The answer needs a drawn frame.
- **How it was found:** in CI, WebKit on Linux lost the last button of Preferences after two of four changes, and once more on the way back (PR 558). The test waits 100 ms after the focus.
- **What was tried on Windows, in WebKit, with the last button of Preferences:**

| Slowed by itself | First answer after the focus | Before the repair | After it |
|---|---|---|---|
| nothing | 0.05 to 0.07 s | in view, 4 of 4 | 4 of 4 |
| the observer's answers, by 0.4 s | after the change | out of view, 4 of 4 | in view, 4 of 4 |
| each frame, by 0.15 s of work | 0.2 to 0.7 s | in view, 4 of 4 | 4 of 4 |
| the settings that the dialog loads, by 0.2 s | 0.03 to 0.07 s | in view, 4 of 4 | 4 of 4 |

- **What it does not show:** that CI met this. Work in the page delays the test's own commands too, so the change then always came after the answer. It takes a machine that draws late while the page still answers. The other two suspects, late settings and a scroll of WebKit's own, moved nothing in these runs.
- **The fix:** a control that has just got the focus counts as in view until the observer answers, since the browser brings it there; a wheel or a touch before that ends it.
- **Evidence:** `apps/desktop/src/app/frame/focus-in-view.ts` (b77c3f15); `e2e/focus-in-view.spec.ts`, two tests that hold the observer back by 2 s; the dialog's test and these two passed 20 times each in WebKit. The table comes from a throwaway test, not kept
- **In the real app (B05, 2026-12-28, Windows debug build of 6435a720, nobody at the laptop):** the last button of Preferences stays in view with text to 150 % 0, 50 and 300 ms after the focus, also with the processor slowed six times, and when the window shrinks right after it ([worklog](../sdlc/worklog/2026-12-28-real-app-pr-558.md)). This is WebView2, not WebKit. On the mock page in Chromium the same checks failed 4 of 17 without the repair (f150c1f8).
- **Correction (2026-12-28, after traces on Linux):** this fault does not explain why the button was out of view on the way back too. At 100 % text it is in view by itself, unless something else moved it or the look came too early. It was taken for a consequence of the first loss, wrongly. What the traces confirm is the fault itself: in 112 traced changes of the dialog's test, the observer had never answered when the size changed, though the test waits 100 ms. The loss on the way back is explained in F-353.
- **Evidence level / confidence:** EV-C / Strong for the fault, Weak for its part in the CI failure
- **Affects:** A11Y-05, WCAG 2.4.7, 2.4.11; F-248, F-249
- **Papers:** none

### F-353 · The focused control came back a frame late after a change of size, and once in a while in WebKit it did not come back at all

- **Date:** 2026-12-28 · **Phase:** B02-T06 (repair of F-249) · **Type:** accessibility · **Status:** fixed
- **Statement:** The watch of F-249 noticed a change of size in the frame in which it was laid out, and put the focused control back in the next one. So one frame was drawn without it. WebKit on GitHub's Linux machines needed 0.22 to 0.49 s for that frame in Preferences, the longest dialog.
- **How it was found:** the new test of F-352 failed in PR 558 at 150 % text. A traced run on Linux repeated its four changes 15 times: 21 of 60 were out of view when the test looked, about 0.65 s after the change, and all 21 were in view 1.5 s later. No content had arrived after the focus, and nothing else had scrolled.
- **The fix:** the control is put back at once, in the frame of the change, before it is drawn (`focus-in-view.ts`, 989eddec). A test looks at the frame that was drawn: with the old code the button was 2,125 px below the dialog there in WebKit.
- **A second, rare loss:** the last button of Preferences was out of view after the change to 150 % text and again on the way back, both 0.6 s after the change.

| WebKit on Linux, the dialog's test | Code | Failed |
|---|---|---|
| PR 558, first round | before F-352 | this pattern, once |
| 15 repeats, traced | with F-352, before this fix | 7, of them 2 on the way back from 200 % |
| 15 repeats, not traced | with this fix | 1: this pattern, in the first test of a fresh machine |
| 28 and 20 cold starts, 30 in a row, 12 on a busy machine, traced | with this fix | 0 of 90 |
| 100 repeats of the change to 150 % and back only, traced | with this fix | 0 |
| 100 repeats on ten new machines, not traced | with this fix | 1: this pattern, with its picture |

- **Ruled out, as far as these runs go:** cold starts of the server and the browser; a machine under load; content that arrives after the focus; another scroll position put back by WebKit; fonts that arrive after the focus (tried on Windows, WebKit and Chromium: the dialog keeps its height). None of the traces caught the pattern.
- **What hid it:** the traces. Even cheap notes changed the timing.
- **The rare loss, found and fixed (the same day).** The test's failure now says where everything is, and an untraced run on ten new machines gave the picture, once in 100: at 150 % text the dialog still stood at 3519 of 6543 with the button 2,125 px below it, 1.5 s later too. On the way back it stood at 2369 of 4393, the same place in the content, which WebKit had kept; so the loss on the way back follows from the first.
  - **The cause:** WebKit scrolls to a focused control a moment after the focus (seen before, in F-247). When a frame falls between, the observer rightly says "out of view", and nothing corrects that before the next frame, which is slow on a new machine. The watch then took the control for one that the person had scrolled away from.
  - **How that was tested:** a test forces the order (focus, frames, then the scroll and the change together). The code before fails it in WebKit and Chromium with the same picture, 3511 and 2361. No trace has shown that frame on Linux itself.
  - **The fix:** of a control that has just got the focus, the observer's "out of view" counts only once the control has been in view (727634bd).
  - **What changes for people:** after a scroll by a wheel or by touch nothing changes. Somebody who scrolls with a tool that sends neither, such as voice control, before the observer has seen the control in view, gets it back at the next change of size; that is a frame or two, up to half a second on a slow machine. After it, their scroll is respected as before. The command palette gives the focus back without a scroll, so as not to move the page; a control that was scrolled away from before that comes back at the next change of size too.
  - **Proof:** two untraced rounds on 35 new machines each, with the dialog's test first on most of them. In the first, 144 of 145 runs of that test passed. The other one was out of view 0.6 s after the change and back 1.5 s later: one frame had taken longer than the test waits. The test now waits up to 1 s more for that frame, while the test that no frame is drawn without the control waits for nothing. In the second round every job passed: 145 runs of the dialog's test, 105 of the test that had failed in PR 558, and the whole file five times.
- **Evidence:** runs 52174444083, 52175477838, 52176271153, 52177268856, 52178640102, 52179367323 and 52180915730, and the proof in 52186188097 and 52187120918, on a branch that was never merged; `e2e/focus-in-view.spec.ts`, `a11y_05_no_frame_is_drawn_without_the_focused_control`. On Windows the six affected test files pass in Chromium and WebKit, 159 each
- **Evidence level / confidence:** EV-C / Strong for the late frame, Moderate for the cause of the rare loss on Linux
- **Affects:** A11Y-05, WCAG 2.4.7, 2.4.11; F-248, F-249, F-352
- **Papers:** none

### F-340 · The Inspector showed the default rate and the default reference tone as if the spec had set them, and could not reset either

- **Date:** 2026-12-28 · **Phase:** B05 (affects B05-T02) · **Type:** engineering (accessibility, a mock host that differs) · **Status:** fixed; the rate seen in the real app (2026-12-28, Windows debug build of 44af43dd, driven by keyboard), the reference tone not
- **Statement:** the compiler fills in the rate and the reference tone as whole objects and reports the default at `/substrate/time/pace` and `/context/reference`. The Inspector looked for it one step deeper, at `…/pace/pointsPerSecond` and `…/reference/kind`, and found none. So for a spec that leaves them open:
  - "Default (SDR-19)" and "Default (SDR-17)" were missing, and a button "Reset … to default" was there that did nothing.
  - After a change, the reset took only the inner value away. An empty `pace` or `reference` does not compile, so somebody who changed the rate and reset it lost the sound.
- **How it was found:** by reading, for the coordinator's question what the Inspector says of a rate that the spec leaves open.
- **Why no test saw it:** the mock host and the model's own test had a list of the defaults written by hand, with the Inspector's pointers and not the app core's. The Rust test of `spec_effective` looked at the pitch only.
- **The fix:** a setting knows the part of the spec that the default fills in and a reset takes away. Both lists now have the app core's pointers, the Rust test holds these three, and the mock host refuses an empty pace or reference as the app core does.
- **Evidence:** `crates/sonarithm-app/tests/effective.rs`, `apps/desktop/test/inspector-model.test.ts`, `apps/desktop/e2e/inspector.spec.ts`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** SDR-17, SDR-19, B05-T02
- **Papers:** none

### F-341 · Leaving Presentation mode with a scale in the spec left a spec that does not compile

- **Date:** 2026-12-28 · **Phase:** B05 (affects B05-T06, C04-T09) · **Type:** engineering (integration gap) · **Status:** fixed; the Inspector's switch and Undo seen in the real app (2026-12-28, Windows debug build of 44af43dd, driven by keyboard)
- **Statement:** `music` is refused outside Presentation (SDR-10, `SNR-SPEC-040`). The Inspector's mode switch, its reset and the palette's three mode commands changed the mode alone. So a spec with a scale or a tempo stopped compiling as soon as another mode was chosen.
- **Who could meet it:** only somebody whose spec has `music`, which nothing in the app writes yet. It takes a spec from elsewhere or typed by hand. With C04-T09 everybody could.
- **How it was found:** by reading, for the design of C04-T09.
- **The fix:** the change of mode takes `music` away in the same edit, and the app says so: "The scale was removed, because only Presentation mode has one. Undo brings it back." One Undo brings back both. The mock host refuses `music` in the other modes as the app core does.
- **What stays:** a mode typed in the Spec tab is the author's own text, so nothing is removed there; the check reports `SNR-SPEC-040` with what to do.
- **Evidence:** `crates/sonarithm-app/tests/modes.rs`, which also shows the refusal; `apps/desktop/test/mode-patch.test.ts` and `apps/desktop/e2e/mode.spec.ts`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** SDR-10, SDR-36, B05-T06, C04-T09
- **Papers:** none

### F-342 · What was typed as a dialog opened was lost after a press by a screen reader

- **Date:** 2026-12-28 · **Phase:** B02 (affects B02-T07, B06-T06) · **Type:** accessibility · **Status:** fixed; seen in the real app (2026-12-28, Windows debug build of 44af43dd, driven by keyboard), with a screen reader's press imitated; not yet tried with a screen reader
- **Statement:** React Aria (3.54.0) gives the field of a new dialog its focus one frame late, and only after every CSS transition on the page, if it takes the last input for a screen reader's: a press or a focus that came from no key and no mouse. A shortcut with Ctrl or Cmd does not change that. In that time the dialog itself had the focus. Somebody who pressed the shortcut of the command palette and typed a command's name and Enter at once lost all of it, and the palette stood there empty with every command listed. The same went for a path typed right after Primary+O, and for every dialog of ours that starts in a field.
- **Who meets it:** people who press buttons through a screen reader. After Enter or Space on a button nothing was lost, in the same test.
- **Not affected:** the button behind the dialog. The dialog has had the focus at once since F-298, so the Enter did nothing.
- **How it was found:** `audify.spec.ts` failed twice in WebKit on Linux (PR 565) with an empty palette. Playwright sets a focus in a way that React Aria takes for a screen reader's.
- **The fix:** a dialog tells React Aria as it opens that the keyboard is in use, so its field takes the focus in the same step.
- **A second fault behind it:** the question of "Connect to a live stream…" focused Cancel again in the next frame, whatever had the focus. Once Cancel had the focus in time, somebody who pressed Tab within that frame was put back on Cancel. It now takes the focus again only if the focus was lost.
- **In the tests:** about 35 places typed as soon as the palette was visible, some without waiting at all. They share one helper now, which waits for the field's focus. The tests of this finding do not wait.
- **Evidence:** `apps/desktop/e2e/palette-focus.spec.ts` and `streams.spec.ts`, `f_342_*`, which hold back the frames: without the repairs they fail in Chromium and WebKit (the one with Space passes either way). On Linux, in WebKit, the test of PR 565 as it was: 33 of 40 runs failed without the repair (run 52251721631), none of 40 with it (run 52252312972)
- **Evidence level / confidence:** EV-C / Strong for the mechanism; how often it happens to people is not known
- **Affects:** A11Y-05, KB-01, WCAG 2.4.3; F-176, F-298
- **Papers:** none

### F-354 · A clock that is set back while a table scrolls leaves its rows without mouse clicks until the next scroll

- **Date:** 2026-12-28 · **Phase:** B04-T05 · **Type:** engineering (robustness) · **Status:** worked around on our side; not reported upstream
- **Statement:** React Aria (3.54.0) takes the pointer events from the rows of a table while it scrolls, and gives them back with a timer 300 ms after the last movement. It decides by the wall clock (`Date.now()`) whether that timer must be set. When the clock is set back in between, as a time server or a person does it, the timer is not set, and no row can be clicked, or shown as under the mouse, until the next scroll. The keyboard is not affected.
- **How it was found:** a browser test failed once in WebKit on Linux (PR 558): a cell that was in view was not what a click would hit, for 5 s. The clock was one possible reason.
- **Measured on Windows, with the clock of the page set back between two scrolls:**

| Set back by | WebKit | Chromium |
|---|---|---|
| 100 ms, with the two scrolls 240 to 420 ms apart, in steps of 10 ms | stuck at 3 of 19 distances (290 to 310 ms) | stuck at 7 of 19 (280 and 300 to 340 ms) |
| 5 s | stuck for the 7 s of the test | the same |
| nothing | never | never |

- **What it does not show:** that this was the reason on Linux. The test did not fail again there, in 200 runs with and 200 without that night's other repairs, and nothing says that the clock was corrected. Its failure now names what lies at each point and what takes no pointer events.
- **The workaround:** `DataTable` gives the rows their pointer events back one second after the last scroll, if React Aria has not (`useScrollEnd`). Traced in six runs in the two browsers, they came back after 1.01 to 1.04 s. It heeds the scrolling of the page around the table too, as React Aria does; that part has no test, since no window was found in which the page scrolls far enough.
- **Beside F-309:** the same timer puts the rows back in order in the page. When it is lost, the page stays out of order until the next scroll, and the `aria-owns` of F-309 goes on telling the right order. Seen in both browsers for 2.5 s after a jump, once with and once without the change of the clock: the order told was right throughout, and a click reached its row.
- **Evidence:** `packages/ui/src/components/DataTable.tsx`; `e2e/table.spec.ts`, `f_354_rows_can_be_clicked_after_the_clock_was_set_back`: 3 of 3 runs fail without the workaround and 10 of 10 pass with it, in WebKit and in Chromium, on Windows
- **Evidence level / confidence:** EV-C / Strong for the fault, Weak for its part in the failure on Linux
- **Affects:** B04-T05; every table of the app
- **Papers:** none

### F-390 · NVDA reads the old state of the progress bar as an export starts, although the page already shows the new one

- **Date:** 2026-12-28 · **Phase:** B05-T05 · **Type:** accessibility (screen reader) · **Status:** open; low
- **Statement:** with the repair of F-309 the bar's value text is "0 %" at the moment it gets the focus, and a browser test holds that. NVDA 2026.3.3 still said "Not started, Export of lev.wav, progress bar", and at the second export "100%". 0.12 and 0.15 s later came "Exporting lev.wav.", which is right.
- **Presumed cause, not checked:** NVDA reads the bar from its own copy of the page (browse mode), which is brought up to date a moment after the change. It says the value before the name here, while it says other controls that get the focus with their name first. If so, a new element for each export could help, as it did for F-306. That needs another run with NVDA to know.
- **Also in the table:** as Find goes from one match to the next, NVDA can first say a cell that is no longer selected, once with a value that was not the match before: "2, unselected" on the way from 5 to 22. The match itself came right after, with its right row, five times of five. The table gives the elements of old rows to new ones (F-309), which would account for it; not checked.
- **Lesson:** a test of what the page says at the moment of the focus does not show what a screen reader reads.
- **Evidence:** an agent's run with NVDA 2026.3.3 on a Windows debug build of 7734c84b ([worklog](../sdlc/worklog/2026-12-28-nvda-run-of-the-repairs.md)): two of two exports; `apps/desktop/src/export/ExportDialog.tsx`; `f_309_the_export_tells_which_file_and_where_it_is_as_it_starts`
- **Evidence level / confidence:** EV-C / Strong for what NVDA was given to say, Weak for the cause
- **Affects:** A11Y-17, B05-T05, F-309
- **Papers:** none

### F-391 · The rate field in the Inspector refuses the text that it shows itself

- **Date:** 2026-12-28 · **Phase:** B05-T02 · **Type:** accessibility, engineering · **Status:** repaired after v0.4.0; low; the repair not yet tried in the real app
- **Statement:** Pace shows "8.5 points per second". Somebody who changes only the number, to "7 points per second", and presses Enter gets "Not a number in points/s. Type a number, with or without its unit.", and the spec keeps its value. The field takes the number alone.
- **Who meets it:** those who move the caret into the text. After Tab the whole text is selected, so a typed number replaces it, and Up and Down work. The error is tied to the field and says that the number was not taken; what it says about the unit is wrong.
- **Cause:** the field has no unit (`unit={null}`), so `parseQuantity` takes nothing after the number, while the shown text comes from a message with the words in it.
- **The other fields:** a range in MIDI had the same fault: it shows "84 MIDI" and refused it. No field took the words that a screen reader says, such as "1,400 hertz". A range without a unit gave the error "Not a number in . Type a number, with or without its unit.". The latency in Preferences, the only other field that shows a unit, takes "85 ms".
- **The repair:** a field takes the words around the number in the texts that it writes and says itself, in the form for the old value and for the new one ("7 point per second" where "1 point per second" stood). That holds for every language, also where words stand before the number. The errors name the same words, and a range without a unit has its own.
- **Tests:** `f_391_*` in `packages/ui/test/quantity.test.ts` and `e2e/inspector.spec.ts`, and the story `OwnWords`. Without the repair the tests for the pace and for MIDI and the story fail; with it all pass, in Chromium and WebKit (the story in Chromium)
- **Evidence:** in the real app on Windows (debug build of 44af43dd), one time ([worklog](../sdlc/worklog/2026-12-28-keyboard-walk-before-v040.md)); `apps/desktop/src/inspector/Inspector.tsx`, `packages/ui/src/components/quantity.ts`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** B05-T02, WCAG 3.3.1, 3.3.3
- **Papers:** none

### F-374 · Lost settings ended in the loudest sound

- **Date:** 2026-12-28 · **Phase:** B07 (B07-T01 part 2) · **Type:** engineering (hearing safety) · **Status:** fixed; not yet heard by a person
- **Statement:** The default volume is 0 dB, the highest there is. A settings file that was damaged without a good copy, came from a newer version, or could not be read gave these defaults. Somebody who had set −30 dB heard the next sound 30 dB louder, without a word about the volume.
- **How it was found:** by reading how settings are loaded, while the quiet first start (HS-03) was designed.
- **The fix:** these starts have −20 dB too, and their notice says that the volume starts low. The last good copy keeps the person's own level. −20 dB is INFER: no study gives the number.
- **Evidence:** `f_374_lost_settings_start_quietly` in `crates/sonarithm-app/src/settings.rs`
- **Evidence level / confidence:** EV-D / Moderate
- **Affects:** HS-03, F-286
- **Papers:** none

### F-375 · A text of the UI is not noticeably later when it goes through the app core's queue

- **Date:** 2026-12-28 · **Phase:** B07 (B07-T01 part 1) · **Type:** engineering (measurement, accessibility) · **Status:** new
- **Statement:** With nothing playing, a text sent with `announce` was in the live region a median of 0.4 ms later than the 50 ms that every text waits there anyway. 95 % were at most 11.1 ms later, and the largest difference was 16.5 ms. None of 200 was more than 50 ms later, and none was lost. The limit was more than 50 ms in 5 % of cases (INFER).
- **Method:** the real app on Windows, a debug build of 6a7f0a1e with a settings folder of its own, on the owner's laptop after 10 minutes without input or builds. 200 pairs, one way right after the other and in changing order: a 50 ms timer in the page, as the announcer has one, and `announce` until the text was in the live region. The timer alone took a median of 55.4 ms (95 %: 66.0), the whole way through the app core 54.6 ms (95 %: 66.2)
- **What it does not say:** one run on one machine, with no data open, no sound and no screen reader. When a screen reader speaks the text was not measured. The first way is a timer and not a whole announcement, so the difference is an upper bound of what the queue adds, within the timer's own variation
- **Evidence level / confidence:** EV-C / Moderate
- **Affects:** ADR-0017 "Announcements from the UI", B07-T01, B07-T11, A11Y-17
- **Papers:** none

### F-370 · A cargo target folder shared by worktrees can test another branch's code

- **Date:** 2026-12-28 · **Phase:** C05 · **Type:** engineering · **Status:** new
- **Statement:** With one `CARGO_TARGET_DIR` for several git worktrees, cargo counted a workspace library that another worktree had built as up to date, because it names workspace crates by relative path and compares file times. A build at 00:27 used the `sonarithm-i18n` built at 00:12 from another branch, since this branch's sources were last changed at 23:48.
- **Evidence:** C05-T05: `civil_from_days`, present in the source, was "not in the root" of the crate; `debug/deps/sonarithm_i18n-*.d` names `crates\sonarithm-i18n\src\lib.rs` without its worktree. After touching every tracked file under `crates`, `apps`, `bindings` and `xtask`, the same command built this branch's crates. Cargo 1.99.0, Windows. When the branches differ only inside a function, nothing fails, so green results from such a folder prove nothing without that step
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** local verification with shared target folders; CI builds each branch in its own folder and is not affected
- **Papers:** none

### F-371 · A confidence column of nothing but nulls in JSON is refused

- **Date:** 2026-12-28 · **Phase:** C05 · **Type:** engineering · **Status:** new
- **Statement:** Inline or file JSON whose `__snr_conf` is null in every row fails to compile with `SNR-DATA-041` ("must be Float32 or Float64, not Utf8"), although null means "not applicable" (03 §4): the JSON reader gives a column of nulls the type text.
- **Evidence:** the property test of C05-T05 (`crates/engines/sonarithm-echometric/tests/describe.rs`) with two `exact` rows; its data now leaves the key out. Not repaired: it belongs to the data layer
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 03 §4
- **Papers:** none

### F-372 · Reserved provenance columns without a value load in every format

- **Date:** 2026-12-28 · **Phase:** maintenance · **Type:** engineering · **Status:** new
- **Statement:** The repair of F-371: a `__snr_conf` or `__snr_prov` column of nothing but nulls is now read as "no confidence" or `exact` in every row, whatever type the reader gave it. Before, a confidence column of nulls was refused in JSON, NDJSON and CSV, and a class column was refused in Arrow when its type was null or a number.
- **Evidence:** `f_371_a_reserved_column_of_nulls_is_read_whatever_its_type` (five Arrow types, one canonical form) and `f_371_files_with_reserved_columns_of_nulls_load` in `sonarithm-data`. Only tables that stopped with `SNR-DATA-041` before are read differently, so no fingerprint of a file that loaded before changes. A confidence written as text still stops loading, a data column of nulls keeps its type, and in a table without rows the type of the column is checked as before (the fuzz input `ipc-empty-union.arrow` is still refused)
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 03 §4
- **Papers:** none

### F-373 · Practice with feedback, not training as such, lowered the error in reading values by ear

- **Date:** 2026-12-28 · **Phase:** B07 · **Type:** literature · **Status:** new
- **Statement:** Of four kinds of training for reading values from a sonified graph (20–25 minutes, 40 sighted students in five groups, tested at once), only practice with feedback did significantly better than an unrelated task: adjusted RMS error 8.45 against 25.04 dollars. Practice alone (22.47), visual prompts (14.38) and an explanation of the task (18.00) did not differ significantly. In a second study, 150 students with explanation and practice with feedback (25–30 minutes) had an error of 10.50 against 17.64 dollars without training.
- **Evidence:** Walker & Nees (2005), ICAD 2005, [PDF of the authors' laboratory](https://sonify.psych.gatech.edu/publications/pdfs/2005ICAD-WalkerNees-training.pdf) (`walker2005training`), read in full; Smith & Walker (2005), study 2, *Applied Cognitive Psychology* 19(8):1065–1087, [doi:10.1002/acp.1146](https://doi.org/10.1002/acp.1146) (`smith2005effects`), its study 2 read. The first paper was still gathering data. Neither shows an effect for blind listeners, for another task, after days, or for a shorter training. In the second, a dynamic reference tone helped untrained listeners and not trained ones; SONARITHM has that tone on by default, so its tutorial may gain less
- **Evidence level / confidence:** EV-L / Moderate (two studies of one laboratory, sighted students)
- **Affects:** SDR-37, A11Y-30; H-10; B07-T01. Corrects F-013, which quoted a handbook's summary
- **Papers:** P05

### F-360 · Whole numbers written in a spec are read as decimals, so the rules for years, identifiers and small scales do not reach them

- **Date:** 2026-12-28 · **Phase:** C05 (affects A04) · **Type:** engineering (data typing) · **Status:** open; found while building C05-T09 and not part of it
- **Statement:** the same five rows give other field types when they stand in the spec (`"kind": "inline"`) than when they come from a CSV file. The rules that need whole numbers (03 §3.1) apply only to the file.

| Column | Values | From a CSV file | Inline in the spec |
|---|---|---|---|
| `year` | 2020 to 2024 | temporal; role x as the first date or time field | quantitative; role x as the first increasing number field |
| `station_id` | 7000 to 7004 | nominal, role id | quantitative, no role |
| `rating` | 1 and 2 | ordinal | quantitative |
| `height` | 3.5 to 7.2 | quantitative | quantitative |

- **Cause:** a spec's numbers are kept as `f64` (`JsonValue::Number`, as RFC 8785 treats them for hashing). The inline source writes them out as JSON again for the reader, where 7000 has become `7000.0`, and a column of such values is read as decimals.
- **What it means:** `sonarithm suggest` offers an identifier as pitch when the table is inline. Everything else that reads a field's type or role meets the same difference. In this example the sound itself was not compared.
- **What helps today:** declare the field's type in `data.fields`. Declarations are merged before the types are inferred (03 §3.1), whatever the source. The test for this uses a file, not an inline table.
- **Ways to repair it,** none chosen; each needs a decision and a review of the Score snapshots:
  1. **The inline source writes a number without a fraction as a whole number.** The smallest change, and both sources then agree. The column's type is part of the data fingerprint (RFC-0008 §3), so every spec with an inline column of whole numbers gets another fingerprint, and it no longer matches manifests, projects and replication records made before. Its types and roles change too, and with them its Score where a default rests on them.
  2. **The same, only from the next spec version on.** Existing specs keep their fingerprints and Scores. The cost is an RFC for the spec language, and two behaviours to keep and test for good.
  3. **The type rules also look at inline decimals that are all whole.** The table stays as it is, and so do the fingerprints. Types, roles and some Scores change as in the first way, so the same fingerprint can then belong to two Scores, told apart only by the version. A column that is decimal by nature and holds only whole values by chance is then read as whole numbers.
- **Evidence:** `sonarithm --json inspect` at 63fe32a9 on two specs that differ only in the source; `InlineSource` in `crates/sonarithm-compiler/src/data.rs` and `JsonValue` in `crates/sonarithm-spec/src/json.rs`
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 03 §3.1, FR-132, C05-T09, A04
- **Papers:** none

### F-361 · Trying the lint's fixes takes a compile each: about 1.5 seconds on 100,000 rows

- **Date:** 2026-12-28 · **Phase:** C05 (T11) · **Type:** engineering (performance) · **Status:** answered by the design: the list comes first, and the fixes are worked out outside the lock on the app core
- **Statement:** the app offers a fix for a lint finding only after it has compiled the spec with it. On small data nobody notices; on 100,000 rows the work is far above the 100 ms that a list may take to appear. Listing the findings alone takes 0.1 ms at either size.

| Two tracks, six edits to try | 100 rows | 100,000 rows |
|---|---|---|
| `lint_list` (the findings) | 0.1 ms | 0.1 ms |
| `lint_fixes` (the fixes) | 12 to 18 ms | 1,404 to 1,543 ms |
| one `compile` | 2 to 3 ms | 401 to 474 ms |

- **How:** medians of three runs, each with 20 calls (100 rows) or 5 calls (100,000 rows) through `App::dispatch_json`; `crates/sonarithm-app/tests/checks_timing.rs`, an ignored test. The longest single `lint_fixes` was 2,072 ms.
- **Machine and build:** HW-01 (i7-14650HX, Windows 11), nobody at it, other sessions open but no other build or browser running; release build at fb198a0a, Rust 1.99.0, no audio device.
- **One edit of the six fails on the large data:** at the default 3 points per second 100,000 rows would play for more than nine hours, and a Score may last six. So there is no fix for a pace that is too fast there, and the row says so.
- **Limits:** one laptop, one kind of data (numbers), and a spec made for this. `compile` here is the app's, with the navigation tree and the profiles, so it does not compare with PB-04, which is measured on the compiler alone.
- **Evidence level / confidence:** EV-C / Strong for the order of size, Weak for the exact figures
- **Affects:** ADR-0017 "Checks", C05-T11
- **Papers:** none

### F-362 · Every insight was searched for among all points of its series, so long data with many insights were slow

- **Date:** 2027-01-01 · **Phase:** C05 (T11; affects B03-T01, B03-T09) · **Type:** engineering (performance) · **Status:** repaired in AUDAXIS; what is left of the compile time is open
- **Statement:** the detectors have no limit, and a noisy series of 100,000 rows has thousands of turning points. AUDAXIS went through the points of the series for each of them: when it built the navigation tree, when the next-insight key or the list of insights asked for their order, and when an insight was put into words. The time grew with rows times insights. Now each is looked up by its row. The insights and their order are the same, and no snapshot moved.

| Rows | Insights | `compile`, before | after | `insight_list`, before | after |
|---|---|---|---|---|---|
| 1,000 | 105 | 3.8 to 4.0 ms | 4.1 to 4.2 ms | 1.2 ms | 0.9 to 1.0 ms |
| 10,000 | 869 | 56 to 58 ms | 53 to 54 ms | 33 to 38 ms | 10 to 11 ms |
| 100,000 | 7,692 | 3,382 to 3,446 ms | 2,273 to 2,327 ms | 6,441 to 6,568 ms | 702 to 710 ms |

- **How:** one track of a slow wave with noise, all five detectors on; medians of three runs of 20, 10 and 5 calls through `App::dispatch_json`, both versions in one session (`crates/sonarithm-app/tests/checks_timing.rs`, an ignored test).
- **Machine and build:** HW-01 (i7-14650HX, Windows 11), release build, Rust 1.99.0, no other build running, other sessions open.
- **That nothing else changed:** a property test compares each insight's point with a search from the first point, over rows in another order than they play, filtered series and insights that cover several rows.
- **Still open:** ten times the rows still take about 43 times the compile time (53 ms to 2.3 s). Which detector or step takes it was not measured. An insight that covers several rows, such as a trend segment, still goes through its series when it is put into words.
- **Limits:** one laptop and one kind of data, made to have many insights. An earlier round on the same day gave 4.6 to 4.7 s for the compile before the repair of the tree; only figures of one session are compared here.
- **Evidence level / confidence:** EV-C / Strong for the order of size, Weak for the exact figures
- **Affects:** 08 §2, ADR-0017 "Checks", C05-T11
- **Papers:** none

### F-350 · With the same spec language the Erie importer reaches 10 of 15 channels; most of what is left needs new transforms or speech for single notes

- **Date:** 2026-12-28 · **Phase:** C05-T10 · **Type:** engineering · **Status:** new
- **Statement:** F-081 said that seven of Erie's 15 documented encoding channels had no equivalent. Two of them, `repeat` and `time2`, need nothing new in the spec language, only an importer that looks at the data: the importer now maps 10 of 15. On 15 fixtures (20 specs) the report has 31 approximated and 15 unmapped constructs.
- **Now imported:** `repeat` over one or several fields, as one spec per value or one track per value; `time2`, as durations; `bin` and `aggregate` inside a channel; `variance`, `stdev` and their population forms, from the mean of the values and of their squares; the counts of valid values and the quantiles 0, 0.5 and 1; the scale types `log`, `symlog`, `sqrt` and `pow`; `scale.times`; a time domain; tick intervals; times in beats; rounded bins and bin widths; a `fold` whose names a `repeat` runs over.
- **Still not, and what it would take:**

| Construct | Why |
|---|---|
| `speechBefore`, `speechAfter` | no channel speaks at a single note |
| `postReverb`, `modulation`, `harmonicity`, tone filters, samples, synths, waves | sounds the renderer does not have |
| `density`, `quantile`, `boxplot`, `diffing`, and a `fold` that no `repeat` reads | no transform. The importer could compute them, but the result would stand in the spec as `inline` data and lose its provenance (03 §4) |
| 3D pan | the spatial engine (D03) |
| `roundToNote` | not in Analysis mode (SDR-10) |
| `condition` | the expression language has no choice between two values |
| simultaneous timing | a track places its rows one after another |
| the order of categories in a `domain` | a scale domain is two numbers |
| streaming playback, `ordering`, spoken `config` | belong to a player, not to a spec |

- **What the parts of a repeat need:** a SONARITHM scale spans the rows its track plays. Without a written domain every part of a repeat would be stretched over the whole pitch range, and a group with small values would sound as high as one with large values. The importer writes the span of all parts into each. This holds for any spec written by hand that splits one series into tracks with `filter`.
- **Six readings of the documentation** are reported as approximated each time, because the documentation does not say: how an inline aggregate groups its rows, where rounded bins start, whether a repeat's parts share a scale, whether the time scale spans the ends of `time2`, the constant of `symlog`, and what a tick counts from.
- **Evidence:** `crates/engines/sonarithm-numisona/src/import/erie/`, `tests/erie/` (seven new fixtures, written from the documentation) and the snapshots `erie_gallery__*`; `sdr_05_the_erie_gallery_subset_imports_and_renders` compiles and renders 18 of the 20 specs. The other two are the density fixture's, which have nothing to play without that transform, as the report says. [Erie documentation](https://see-mike-out.github.io/erie-documentation), read on 2026-12-27 and 28; no page states a version. The editor's gallery was used for the names of its examples only
- **The replication gallery** changes with it, in two of its eight Erie examples, which are now eleven specs instead of nine: `frequency` is one spec for each island, and the tones of `interval` last as long as their intervals. Before, the first played three islands as one series and the second gave every tone 0.25 s. The report on these eight has 20 constructs (19 before): a repeat that is imported has more to say than one that is left out.
- **Not checked:** against Erie's own sound. Nobody listened to the results
- **Evidence level / confidence:** EV-C / Moderate (as F-081: the documentation leaves defaults open)
- **Affects:** SDR-05, FR-024, 04 §9, F-081; candidates for the spec: the missing transforms, categories in a domain, speech at a note
- **Papers:** none yet (P01 quotes F-081's numbers for its own commit)

### F-333 · A SoundFont glide stays within about one cent of its curve, over four octaves too

- **Date:** 2026-12-28 · **Phase:** C04 · **Type:** engineering · **Status:** new
- **Statement:** In eight glides on a generated sine SoundFont, up to 4 octaves and up to 2,400 cents per second, the pitch of each period was at most 1.05 cents from the curve. The bound derived from rustysynth's 64-frame block and from half a bend step is 0.95 to 3.49 cents for the same glides.
- **What was measured:** distances in cents, at 48 kHz.

| Glide | Steepest slope | Bend range | Largest distance | Bound | The method's own error |
|---|---|---|---|---|---|
| Inside ±2 semitones, up and down 180 cents | 1,200 cents/s | ±2 | 0.44 | 1.61 | 0.02 |
| 2 octaves up | 1,200 cents/s | ±24 | 0.23 | 1.75 | 0.03 |
| 4 octaves up | 1,200 cents/s | ±48 | 0.69 | 1.89 | 0.10 |
| 4 octaves up | 2,400 cents/s | ±48 | 1.05 | 3.49 | 0.10 |
| 4 octaves down | 2,400 cents/s | ±48 | 0.82 | 3.49 | 0.10 |
| 2 octaves up, at half speed | 600 cents/s heard | ±24 | 0.18 | 0.95 | 0.03 |
| 2 octaves up, at double speed | 2,400 cents/s heard | ±24 | 0.31 | 3.35 | 0.03 |
| 2 octaves up, a loop so short that the note starts again twice | 1,200 cents/s | ±9 | 0.59 | 1.66 | 0.46 |

- **The bound:** `slope × 64 / rate + range / 16,384 × 100` cents, with the slope as it is heard, in cents per second, and the bend range in semitones. rustysynth reads the bend once per block, and one bend step is `range / 8,192` semitones. The test allows the bound plus the method's own error, but every distance was within the bound alone.
- **The method:** the time between two rising zero crossings, interpolated linearly, compared with the curve at the middle of the period. Its own error is the largest distance on held notes over the same pitches.
- **What it does not show:** only a sine was measured, because a period is not found this way in a real instrument. In the last row the periods around the two new starts (35 ms each) are left out: there the old note rings out over the new one. Nobody has listened to a glide on a real instrument (HP-21), and it plays the sample of its first key throughout.
- **Evidence:** `crates/sonarithm/tests/soundfont_glides.rs`, which prints these numbers with `--no-capture`; Windows, rustysynth 1.3.8, debug build
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** C04-T11, SDR-10, FR-071, ADR-0014, F-284, F-287
- **Papers:** none

### F-355 · Area charts in an image are read along their edge within 1.5 % median error; before, half their values were missing or half as high

- **Date:** 2026-12-28 · **Phase:** C02 (maintenance, #519) · **Type:** benchmark (accuracy) · **Status:** recorded; v0.4.0 has the old reader
- **Statement:** an area's fill is one solid shape on the zero line, and the raster reader took it for a wide bar, or for a curve through the middle of the fill. It now reads the edge. Median error per clean render, relative to the largest value, over 1x, 1.5x, 2x and 1x without anti-aliasing:

| Chart (20 weekly values) | Before | Now | Worst single value now |
|---|---|---|---|
| Plain | nothing to compare: one point | 0.09 to 0.15 % | 0.27 % |
| Half transparent | 48 % | 0.10 to 0.15 % | 0.26 % |
| Values of both signs | 3.6 to 4.2 %, 4 of 20 values missing | 0.25 to 0.38 % | 1.4 % |
| Steep: every fourth value a tenth | 47 to 48 % | 1.2 to 1.5 % | 3.6 % |

- **Lines and bars did not move:** all 60 rows of the report, JPEG included, are the same with the old and the new reader.
- **Steep edges** lose the most. The steep chart climbs about 10 pixels a column, so half a column beside a tip is 1 %. A mean over 4 columns, as a curve is read, gave 1.5 to 3.0 % there and failed the bar at 1x and 1.5x; a steep window now gives its turning point.
- **JPEG** (reported, not held to the bar): median 0.06 to 1.6 % at quality 90 and 60. In the half transparent chart at quality 60 single values fail: one of 20 is missing at 1x, and one is off by 40 % at 1.5x.
- **What it does not show:** all four charts are drawn by Vega-Lite from the same 20 values. No area from another tool, no photo or screenshot, no area on a category axis and no two areas in one corpus chart were measured; the last two and stacked areas have drawn unit tests only. An area that is level over most of its width reads as a bar, and a fill so pale that it is nearly grey is not found.
- **Method:** `accuracy::raster` compares a curve on a number axis at the known x values, interpolated between the points read. Before, it wanted equal x values, which no curve read from pixels has. The figures "before" are the old reader under this harness and on this corpus.
- **Evidence:** `crates/engines/sonarithm-plotsona/src/raster/areas.rs`, `accuracy::raster::the_raster_corpus_meets_the_c02_accuracy_bar`; Windows, debug build
- **Evidence level / confidence:** EV-C / Moderate (one drawing tool)
- **Affects:** C02-T04, C02-T08, C02-T12, DS-007, F-242, FR-007
- **Papers:** none

### F-356 · On steep curves the vector reader misses its 0.5 % curve bar, because Vega draws its axes up to a pixel beside the marks

- **Date:** 2026-12-28 · **Phase:** C01 (affects C01-T07) · **Type:** engineering (accuracy) · **Status:** closed, left as it is
- **Statement:** two of the area charts drawn for F-355 were also scored as SVG. Every value was within 0.25 %, but the error along the curve was 0.76 % (values of both signs) and 1.22 % (steep), against a bar of 0.5 %. The plain and the pale chart had 0.21 %.
- **Where the axes are:** a tick's position minus that of a data point of the same value, measured in the corpus drawings. The first version of this finding said half a pixel for Vega; its ticks are rounded as well.

| Tool | Tick minus data, in pixels | Why |
|---|---|---|
| Vega-Lite 6 (vl-convert 1.9.0) | 0.04 to 0.96, half a pixel on average | It moves the axis by half a pixel and rounds each tick to a whole one, both by default |
| D3 7.9.0 (jsdom) | 0.5 | `axis.offset`; by its documentation 0 on a high-resolution display |
| Plotly (Kaleido 1.5.0) | 0, within 0.006 | No offset |

- **Reading:** on a curve that climbs 10 pixels per pixel, half a pixel is 5 pixels, or 1 % of a plot 480 pixels high. That this is the whole error is inferred from its size, not tested.
- **Why it is left:** the tools differ, so one correction for all would make Plotly's charts worse. An SVG mostly shows which tool drew it, but a PDF and an image do not, and a value must not depend on whether the same chart comes as SVG or as PDF. Every value is well within the bar; the error shows only between the points of steep curves.
- **What was done:** the three new drawings are in `tests/corpus/svg-raster`, which only the raster part reads, so the C01 report and its snapshots are unchanged. The raster figures of F-355 contain the same offset.
- **Evidence:** a run with the drawings in `tests/corpus/svg`, not committed
- **Evidence level / confidence:** EV-C / Strong for the error, Moderate for the cause
- **Affects:** C01-T07, C01-T08, DS-007, F-167
- **Papers:** none

### F-357 · In a chart image, a line that stays at zero beside a larger one was read as one bar

- **Date:** 2026-12-28 · **Phase:** C02 (affects C02-T04) · **Type:** engineering (accuracy) · **Status:** fixed after v0.4.0; **v0.4.0 has it**
- **Statement:** the raster reader takes a colour for bars when level pieces that stand on the zero line hold at least 80 % of its pixels. A line that stays at zero, but for a small hill, meets that: it lies on the row where bars stand. In a drawn chart of two lines with 20 values each, v0.4.0's reader gave one single point for the line at zero (0.18 at week 9.5) and lost its hill of 1.2, without a warning. The larger line was read rightly.
- **Who meets it:** a chart image in which one line stays near zero while another sets the scale, such as a rare event beside a frequent one. A line alone in its chart is hardly concerned: one steep peak over the height of the plot holds more than 20 % of the pixels.
- **How it was found:** a unit test for the area charts (F-355) drew such a line and got a histogram.
- **The fix:** a colour is a line at zero, not bars, when it runs across at least half the plot without gaps and leaves the zero line where it rises; bars rise from it. Bars that all touch and are all as low as a line is thick cannot be told from one, and are now read as a line.
- **Measured** on that chart, rendered by Vega-Lite at 1x, 1.5x, 2x and 1x without anti-aliasing:

| Reader | Points compared, of 40 | Median error | RMS-F1 |
|---|---|---|---|
| v0.4.0, and before the fix | 20 | missing | 0.67 |
| Fixed | 40 | 0.08 % | 0.999 |

- **Nothing else moved:** the 100 other rows of the accuracy report are the same.
- **What stays:** as JPEG the smaller line is still lost in 4 of 6 renders, as other lines are (F-183).
- **Evidence:** `f_357_a_line_at_zero_is_a_line` and `f_357_low_bars_stay_bars` in `crates/engines/sonarithm-plotsona/src/raster/extract/tests.rs`; `vl-line-zero` in DS-007's raster part; the first test and the corpus chart fail with the reader of v0.4.0 (1de1ff1a)
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** C02-T04, C02-T08, DS-007, F-183, F-355, FR-007
- **Papers:** none

### F-334 · After Pause and Play inside a glide, live MIDI output is silent until the glide has moved 2 semitones

- **Date:** 2026-12-28 · **Phase:** C04 (affects C04-T06, C04-T09, C04-T12) · **Type:** engineering (live output) · **Status:** resolved on 2027-01-01 (C04-T12, part 2): the glide is started again at its last point
- **Statement:** On Pause, Play and a seek, the player sends "all notes off" to a MIDI port. When playback goes on inside a glide, it sends only that glide's next pitch bends. A bend starts no note, so the glide stays silent until it is more than 2 semitones from its key and its note starts again. A glide that stays within 2 semitones is silent to its end.
- **Why it matters:** a line chart is often one glide, so one pause can silence the rest of it. The sound engine does start a glide again part-way, for this reason.
- **Who meets it:** `sonarithm play --midi-out` today, and the desktop app with C04-T09b.
- **Not touched:** OSC, where each point of a glide is a whole message with pitch, gain and pan; single notes, which are not started again part-way after a pause or a seek, as with a SoundFont.
- **Repair (approved 2026-12-28, together with F-331):** the player keeps what sounds in the other program, and starts the glides at the playhead again after Play or a seek.
- **Evidence:** read in `LivePlayer::advance` (`crates/engines/sonarithm-axonote-live/src/lib.rs`) and `Step::Move` in `midi_schedule` (`crates/engines/sonarithm-axonote/src/live.rs`) at 25b30bce. Shown on 2027-01-01 by `f_334_a_glide_sounds_on_after_a_pause_and_a_seek`, which fails on the code before: after Play the pitch bend stands at 50 cents and no note sounds
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** 07 AXONOTE, C04-T06, C04-T09, C04-T12, SDR-10, FR-072
- **Papers:** none

### F-335 · A SoundFont sounds the same in every render of one build, and differs by a fifty-millionth of full scale between a debug and a release build

- **Date:** 2027-01-01 · **Phase:** C04 (affects C04-T04, C04-T11) · **Type:** engineering (determinism) · **Status:** explained; no reference changed
- **Statement:** the golden case `soundfont-glide` reported a changed hash on the same Windows machine and the same code. The reference is a release render, as in CI, and the check was a debug build. Every release render is identical to the reference. Every debug render has one other hash, and the two differ by at most −154 dBFS.
- **Cause:** rustysynth works out a voice's pitch with `2_f32.powf(x)` of the standard library. An optimised build turns that into `exp2(x)`. Of 48,001 values from −2 to 2, 27 differ between the two; at the optimisation levels 1, 2 and 3 all are equal.
- **Not a render that differs from one time to the next (ADR-0013):** three renders one after the other, eight at once, and the block sizes 64, 256 and 1,024 gave one hash in each build. The render uses one thread.
- **What is touched:** the sound of SoundFont tracks alone. The other SoundFont case, with a few plain notes, happens to be equal in both builds. The other 18 cases use `sonarithm_core::math` and are equal.
- **Consequence:** ADR-0013's row of 2026-12-07 says that SoundFont audio is deterministic "on one platform". It is so for one platform and one kind of build, as its row of 2027-01-01 says. `cargo xtask golden` now says so in a debug build; the references are checked with `--release`.
- **Evidence:** f297849a on HW-01, Windows, Rust 1.99.0, rustysynth 1.3.8; `xtask golden` and `--render-set` in both builds, `--compare` between them
- **Evidence level / confidence:** EV-C / Strong
- **Affects:** ADR-0013, C04-T04, C04-T11, testing-strategy §5
- **Papers:** none

### F-332 · On GitHub's Macs a sleeping thread wakes so late that the silent test output plays at a third to a half of real time

- **Date:** 2026-12-28 · **Phase:** B06 (affects A05-T10, B06-T07) · **Type:** engineering (test device, soaks) · **Status:** resolved on 2027-01-01: the null output makes up a late wake of up to 200 ms, and both soaks keep time on the same kind of machine
- **Statement:** the null output, a thread that sleeps from block to block, does not keep time on GitHub's macOS machines. Its thread wakes late: a sleep of 10 ms with no audio at all lasts 36 ms there. Lost time is never made up, so the nightly `stream-soak` fell 10 s behind the data (limit 5 s) and failed. Rendering is not the cause: in the stream soak no block took longer than 1.4 ms, of the 5.3 ms it had.
- **How it was found:** the null output now counts its xruns by cause (`NullTimes`). A late wake: the block would have been ready if its thread had woken on time. A slow render: it took longer than a period by itself. That is measured by the clock, so it includes time in which the system ran something else. Both are xruns, as before.
- **The two soaks, 120 s each:** one run on 2026-12-28, an `Apple M1 (Virtual)` with 3 cores, macOS 26.7.3.

| | Allocation soak, debug build, 128 frames | Stream soak, release build, 256 frames |
|---|---|---|
| Share of real time | 50.4 % | 34.4 % |
| Xruns after a late wake | 10,373 | 3,521 |
| Xruns after a slow render | 144 | 0 |
| Longest late wake | 104.5 ms | 145.3 ms |
| Longest render | 49.7 ms | 1.4 ms |
| Time overslept | 82.1 s | 95.9 s |
| Time spent rendering | 14.0 s | 0.5 s |

- **Sleeping alone, 500 times each, before any audio:**

| Sleep asked for | Late by, median | Late by, 90 % | Late by, most |
|---|---|---|---|
| 0.5 ms | 2.1 ms | 3.3 ms | 3.8 ms |
| 1 ms | 4.2 ms | 6.5 ms | 6.6 ms |
| 2.6 ms | 8.1 ms | 11.1 ms | 48.5 ms |
| 5 ms | 14.7 ms | 21.1 ms | 29.6 ms |
| 10 ms | 25.7 ms | 40.0 ms | 46.9 ms |

- **The repair:** the null output keeps its timetable over a late wake of up to 200 ms and renders the blocks that are due at once. Every late wake is still one xrun. A longer one and a slow render stay lost. 200 ms is an engineering limit: longer than every late wake seen (151 ms at most), and far shorter than the 5 s by which the stream soak judges.
- **With the repair:** one run on 2027-01-01, the same kind of machine.

| | Allocation soak, 120 s | Stream soak, 300 s |
|---|---|---|
| Share of real time | 97.9 % | 100.0 % |
| Xruns after a late wake | 12,264 | 12,131 |
| Xruns after a slow render | 221 | 2 |
| Longest late wake | 74.5 ms | 150.6 ms |
| Time made up | 64.7 s | 242.3 s |
| Playhead behind the data, at most | | 2.75 s (10.00 s before), no break |

- **Compared with Windows (HW-01):** late by 0.4 to 0.6 ms (median) for the same sleeps, and 99.8 to 100 % of real time in soaks of 20 and 30 s.
- **Why it came up only now:** the allocation soak has run at 36 to 39 % of real time on macOS since October. The stream soak passed on 56 nights because a playhead that was too far behind jumped over the rows. Since the repair of F-313 it plays them 1.5 times as fast, which cannot make up for an output this slow.
- **What this does not show:** no real output on a Mac was measured, here or before. So a fault there is not ruled out, and a green soak on the null output says nothing about dropouts on a Mac. The machine is a virtual one; whether a real Mac wakes this late is open. The slow renders of the debug build (144 and 221, about 0.5 % of its blocks) were not looked into; they are why its soak stays a little below real time.
- **Not known:** why the thread wakes late. The delay grows with the sleep, which fits a system that puts timers together to save power (INFER). F-041 met the same with a channel of 30 messages a second.
- **Consequence:** `late callbacks 0` on the null output proves nothing, because that counter reads the null output's own clock.
- **Evidence:** run [52343782347](https://github.com/DuhItzAniket/SONARITHM/actions/runs/52343782347) of the temporary branch `diag/null-output` (deleted), with a histogram and the bare sleeps that are not in the product; run [53076856255](https://github.com/DuhItzAniket/SONARITHM/actions/runs/53076856255) with the repair; the failed night is run [52087775102](https://github.com/DuhItzAniket/SONARITHM/actions/runs/52087775102)
- **Evidence level / confidence:** EV-C / Strong for the late wakes on that machine, two runs; the cause inside macOS is a guess
- **Affects:** A05-T10, B06-T07, PB-11, testing-strategy §9.3, F-041, F-313
- **Papers:** none

### F-376 · Not-a-number values of Parquet and Arrow files stay in the data, where every other reader makes them missing

- **Date:** 2026-12-28 · **Phase:** B04 (affects A04, B04-T05) · **Type:** engineering (data) · **Status:** open
- **Statement:** 03 §5 says that NaN becomes a missing value as a file is read, with a diagnostic. The readers for CSV, JSON and spreadsheets do that. The one for Parquet and Arrow files does not: the value stays, and no diagnostic names it.
- **What follows:** the table writes "NaN", while speech says "no value" for the same cell. The search for "no value" does not find it. In a sorted table it counts as larger than every number, so it comes first in descending order, where missing values come last.
- **Not repaired here:** showing it as missing in the table alone would be one line, but the sorted table would then begin with cells that say "no value". The right place is the reader, which changes the data that a fingerprint is made of, so it needs a look of its own.
- **Evidence:** one Parquet file written by our own code, in the app core at d0d789d5: `table_page` gives NaN as a value. The sorting was read from the code.
- **Evidence level / confidence:** EV-C / Strong for the page, Moderate for the rest
- **Affects:** 03 §5, B04-T05, B04-T09
- **Papers:** none
