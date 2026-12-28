# Datasets and stimulus generators

> **Status:** Baseline v1 (2026-10-18). **Owner:** Research lead.
> **Related:** [evaluation plan](evaluation-plan.md) · [experiments](experiments/README.md) · [hypotheses](hypotheses.md) · [benchmarks log](benchmarks-log.md) · [roadmap](../planning/roadmap.md) (A07, A08, C01–C05) · [ADR-0013](../decisions/0013-determinism-and-provenance.md)

This registry lists every dataset and stimulus generator that SONARITHM's examples, tests, benchmarks and studies use. An item gets an ID when it is planned and keeps it for life. A study or paper may use only registered items.

## Policy

- **Licences.** Datasets and stimuli created by the project: CC BY 4.0, as the research report suggests for example datasets and stimuli. Generator code: MIT OR Apache-2.0, like the rest of the codebase.
- **Provenance.** Each item records its source, its generator version and seed (if synthetic), and a stable data fingerprint. Rendered stimuli carry a render manifest (engine version, spec hash, data fingerprint, seed, sample rate, block size).
- **Synthetic first.** Examples and test corpora are generated from known data wherever possible. That keeps licences clean, gives exact ground truth and contains no personal data.
- **External data.** No external dataset is redistributed or used in a paper until its licence has been verified and recorded here. The kickoff research did not verify licences for the public sources listed below.
- **Personal data.** Registered datasets contain none. Participant data from studies is governed by each protocol's data-management section, not by this file.

Status vocabulary: `planned` → `available` (committed or archived, with fingerprint) → `retired`.

## Example datasets (A07 gallery, CC BY 4.0)

The roadmap's A07 examples gallery ships five datasets under CC BY 4.0, in [`examples/`](../../examples/README.md) with a spec each and a notebook. All five are synthetic: `cargo xtask gallery` writes them as CSV from NUMISONA's seeded generators (`sonarithm_numisona::examples`, generator version: the crate's, seeds as listed), and CI checks that they regenerate byte for byte. The fingerprint is the data fingerprint (03 §2) of the CSV as the `file` source reads it, as recorded in the Score header and render manifests: the first 8 and last 7 hex digits, recomputed on 2026-11-26 from `sonarithm render` manifests under fingerprint scheme 2 (RFC-0008), which hashes values rather than Arrow's bytes, so an Arrow upgrade no longer moves them. Nothing checks these values automatically, so recompute them after any change to the data or to the fingerprint's encoding.

| ID | Dataset | Purpose | Shows | Provenance | Status |
|---|---|---|---|---|---|
| DS-001 | Daily temperature series | First-run example; a concept with positive polarity | Pitch mapping, concept table (SDR-12), tick track (from B03) | Synthetic (seasonal curve plus noise), `examples::temperature`, seed 1; 120 rows, `examples/data/ds-001-temperature.csv`; fingerprint `3e4bb04b…107da3c`; CC BY 4.0 | available |
| DS-002 | Price series | Flagged-polarity concept; link to the Smith & Walker replication | Polarity flag and explicit polarity (SDR-14, SDR-15), redundant duration (A11Y-13); the dynamic reference tone (SDR-17) joins with AUDAXIS (B03) | Synthetic, `examples::prices` (a rise then a fall), seed 2; 20 rows, `examples/data/ds-002-prices.csv`; fingerprint `1df7c5ef…13b8856`; CC BY 4.0. Not GEN-002: the replication's series lives in the A08 gallery | available |
| DS-003 | Multi-series line chart (3 series) | Concurrent series | Timbre and pan separation (SDR-26), timbre as well as pan (A11Y-14) | Synthetic, `examples::regions`, seed 3; 36 rows (12 months × 3 regions), `examples/data/ds-003-regions.csv`; fingerprint `c9ebb4fa…dedd85d`; CC BY 4.0 | available |
| DS-004 | Categorical bar data | Categorical channel | Timbre for categories (SDR-25), bar design (zero-based pitch, redundant duration) | Synthetic, `examples::fruit` (fixed values); 5 rows, `examples/data/ds-004-fruit.csv`; fingerprint `d65f69e0…63bac30`; CC BY 4.0 | available |
| DS-005 | Dense signal with transient events | Density switch and audification | Mark switching (SDR-20, experimental); audification (SDR-31) joins with CURVASONA (C03) | Synthetic seismogram-like signal (noise plus three transients), `examples::signal`, seed 5; 2000 rows, `examples/data/ds-005-signal.csv`; fingerprint `dce8065e…c338a55`; CC BY 4.0 | available |

## Engineering and test corpora

| ID | Corpus | Used by | Contents | Provenance | Status |
|---|---|---|---|---|---|
| DS-006 | Performance benchmark set | A04, A05, A06; [benchmarks log](benchmarks-log.md) | A 1M-row CSV; a 4-track, 10k-event benchmark Score; 100k rows × 4 tracks and 1M-row compile inputs | Synthetic, seeded | planned |
| DS-007 | Exact-source chart corpus (50 charts) | C01 exit criterion (≤ 0.5% relative error, correct provenance class) | Office chart XML (XLSX, PPTX, DOCX), SVG, Vega/Vega-Lite/Plotly/Highcharts JSON and vector PDFs with ground truth | Generated by the project from DS-001 to DS-004 (CC BY 4.0) into `crates/engines/sonarithm-plotsona/tests/corpus/`, with scripts in its `generate/` folder (dev-only tools from the C01-T02 table). Office part (C01-T05): 22 charts, seven kinds in XLSX (XlsxWriter 3.3.0), PPTX (python-pptx 1.0.2) and DOCX (python-docx 1.2.0 with the PPTX chart part and workbook), plus a date-axis line, each with a `.truth.json`. Chart-JSON part (C01-T06): 24 charts, Vega-Lite 8 (one in an HTML page), Vega 4, Plotly 7 from plotly.py 6.7.0 (one HTML page) and Highcharts 5 written from its documented format (one HTML page). SVG part (C01-T07): 12 charts, the same data drawn by Vega-Lite (vl-convert 1.9.0, 5), Plotly (Kaleido 1.5.0, 4) and D3 7.9.0 in jsdom 24.1.3 (3); pie truths are shares in percent. Vector-PDF part (C01-T08): the 9 Vega-Lite and Plotly charts exported as PDF (vl-convert through svg2pdf, Kaleido through Skia), from the same generator with `--pdf`. Raster part (C02-T03): the 12 SVG charts rasterized with vl-convert 1.9.0 (resvg, anti-aliased) at 1x and 2x into `tests/corpus/raster/` (24 PNGs, `generate/raster.py`), truths copied with the class `cv_estimate`; C02-T08 adds the line and bar charts at 1.5x and at 1x without anti-aliasing (`shape-rendering="crispEdges"`), 36 PNGs in all; #519 adds the plain area chart at the same two extra settings and three more area charts from DS-002 (steep, values of both signs, half transparent; drawings in `tests/corpus/svg-raster/`, which only this part uses), 50 PNGs in all; F-357 adds a chart with a line at zero, 54 PNGs, all from the project's own generator (no third-party chart file). JPEG variants are made in memory by the harness with the `image` crate (MIT OR Apache-2.0) and not committed; Pillow was not used, its MIT-CMU licence being outside the allowlist | in available: 67 charts (Office 22, chart JSON 24, SVG 12, vector PDF 9; 1,778 values) scored by the C01-T11 harness (`accuracy.rs`, CI job `chart-accuracy`; [F-167](findings-log.md#f-167--all-67-corpus-charts-extract-with-the-right-class-within-015--and-an-rms-f1-of-at-least-0998)). No third-party chart file is in the corpus: every chart is drawn by the generators from DS-001 to DS-004 |
| DS-008 | Raster chart corpus | C02 exit criterion (median relative error ≤ 2%) | Clean line and bar charts rendered from known data at several resolutions | Generated by the project | planned |
| DS-009 | Function test suite (40 classic curves) | C03 exit criterion | Expressions with known zeros, extrema, inflections, asymptotes and undefined regions | Written by the project | planned |
| DS-010 | Labelled detector data | C05 exit criterion (precision and recall per detector) | Series with labelled extrema, outliers, change points, periodicity and trend segments | Synthetic, seeded | available: extrema from GEN-002, outliers from GEN-011 (C05-T02), change points and periods from GEN-012, trend segments from GEN-001 (C05-T03) |

## Stimulus generators

Generators are part of the ECHOMETRIC harness ([architecture/07-engines.md](../architecture/07-engines.md)). Where a generator reproduces a published protocol, its documentation lists the published parameters next to SONARITHM's and justifies every difference.

| ID | Generator | Published basis | Key parameters | Used by | Phase | Status |
|---|---|---|---|---|---|---|
| GEN-001 | Trend reversals × density | Nees & Walker 2008 (`nees2008density`): 1, 2, 4 and 8 points/s × 0, 1, 2 and 3 reversals; a 10-hour day at 1 s per hour; $6–$106; every hour queried (F-110) | `rate`, `reversals`, `hours`, `range`, `shape` (schematic or random), `start`, `noise`, `queries`, `trend-queries`, seed. Rates above 8/s and more than 3 reversals are flagged experimental (H-02) | H-02, H-03, EXP-002; benchmark | A08 | available (v1) |
| GEN-002 | Smith & Walker price series | Smith & Walker 2005 (`smith2005effects`): one series, $50 → $84 → $10 → $50, two values per hour; 20 tones of 0.5 s over 10 s; 40 ms ramps; sine tones "200–1900 Hz"; $ = c·f^0.9256 with c = 0.0765; triangle-wave static or dynamic reference; 10 ms clicks at 1/s; every hour queried (F-111) | `series` (reconstructed or random), `queries`, seed; columns for clicks and both references | H-01, H-10, EXP-001, EXP-009; gallery | A08 | available (v1) |
| GEN-003 | SNR-controlled transit series | Tucker Brown et al. 2022 (`tuckerbrown2022evaluating`): 1000 points, box transits 10% wide and 25% deep, Gaussian noise, SNR = t_d·√N_t/σ at 3, 5, 7, 10, 30 and 100, 0–2 transits (F-112) | `snr`, `transits`, `points`, `width`, `depth`, `baseline`, seed | Benchmark signal-counting task | A08 | available (v1) |
| GEN-004 | Correlation triplets | Elmquist et al. 2024 (`elmquist2024parallel`): choose which of three axes correlates most with a fourth; 300 items, σ = 0.07, extra noise Δσ on two distractors, 0.2–20% (F-113) | `delta`, `sign`, `items`, `sigma`, seed | Benchmark discrimination task | A08 | available (v1) |
| GEN-005 | Magnitude-estimation stimuli | Walker 2002, 2007 (`walker2002magnitude`, `walker2007consistency`) | Sound dimension (frequency, tempo), magnitude levels, concept prompts, seed | H-05, EXP-004 | A08 | planned |
| GEN-006 | Concurrent-stream sets | McGookin & Brewster 2004 (`mcgookin2004understanding`), earcon analogue | Stream count, separation cues, target trend, seed | H-04, EXP-003 | D01 | planned |
| GEN-007 | ERB-separation tone sets | Plomp & Levelt 1965; Glasberg & Moore 1990 (`plomp1965tonal`, `glasberg1990derivation`) | Separation in ERB, register, timbre, seed | H-11, EXP-010 | A08 | planned |
| GEN-008 | Provenance-tagged series | PLOTSONA provenance classes ([engines](../product/engines.md)) | Share and placement of estimated points, provenance class, confidence, seed | H-06, EXP-005 | C02 | planned |
| GEN-009 | Process-monitoring simulation | Hildebrandt et al. 2016 (`hildebrandt2016continuous`) | Stream rate, anomaly type and rate, primary-task schedule, seed | H-09, EXP-008 | B06 | planned |
| GEN-010 | Long-session designs, comfort budget on and off | Fastl & Zwicker 2007 (`fastl2007psychoacoustics`) | Matched information content; sharpness and roughness caps; session length; seed | H-12, EXP-011 | C05 | planned |
| GEN-011 | Labelled outliers | Iglewicz & Hoaglin 1993 (`iglewicz1993detect`): spikes of a stated size in robust standard deviations; a detector test set (DS-010), not a study's stimulus | `points`, `outliers`, `magnitude`, `noise`, `amplitude`, `periods`, seed | C05-T02 precision and recall of `outliers` | C05 | available (v1) |
| GEN-012 | Labelled level shifts and periods | Killick et al. 2012 (`killick2012optimal`): piecewise-constant levels with shifts of a stated size in noise standard deviations, an optional sine of a known period; a detector test set (DS-010), not a study's stimulus | `points`, `shifts`, `spacing`, `magnitude`, `noise`, `period`, `amplitude`, seed | C05-T03 precision and recall of `changepoints` and `periodicity` | C05 | available (v1) |

**Implementation (A08, C05).** GEN-001 to GEN-004, and GEN-011 and GEN-012 from C05-T02 and T03, live in `sonarithm_echometric::harness::generators`, one module each; the module documentation lists every published parameter with its page next to SONARITHM's choice and marks what the paper does not state. A stimulus carries its ground truth, notes on every departure from the published design, a canonical CSV and its SHA-256, and a manifest (generator ID and version, seed, parameters, digest). Pinned manifests are checked on Windows, macOS and Linux in CI. Generator version 1 is the A08 baseline; any change that alters the bytes for the same parameters and seed raises the version.

**Licence and ethics for all generators:** code MIT OR Apache-2.0; generated stimuli CC BY 4.0; no personal data. Generator versions are recorded in every stimulus manifest, so a study can be re-rendered exactly.

## Public sources to consider

None of these is registered for use yet. Before use, record the licence, the version or access date, and whether redistribution is allowed. Benchmark datasets whose licences forbid redistribution are used for evaluation only, with download scripts instead of copies.

| Source | Why it matters | Possible use | Licence |
|---|---|---|---|
| World Bank Open Data | Basis of PlotQA and WB-ChartExtract ([notes/06 §3](../research/notes/06-chart-extraction-ai.md)) | Realistic example series; extraction tests | To verify |
| ChartQA, PlotQA, ChartX, CharXiv | Standard chart-understanding benchmarks | D04 extraction evaluation | To verify |
| WB-ChartExtract, EpiCurveBench *(preprints)* | Realistic 2026 chart-to-table benchmarks | D04 extraction evaluation | To verify |
| TESS data-validation time series | Used in ICAD sonification work (`riber2022tess`) | Astronomy examples; transit tasks with real data | To verify |
| NASA Chandra data used in "A Universe of Sound" (`arcand2024universe`) | Outreach sonification at scale | Presentation-mode examples | To verify |
| GEOFON Seismic Network (GE), GEOFON Data Centre, GFZ ([doi:10.14470/TR560404](https://doi.org/10.14470/TR560404)); [OD-31](../planning/open-decisions.md) | Audification as in Dombois 2001 | Two clips of station MORC's BHZ channel: the 2020 Petrinja (10 min) and 2021 Kermadec (60 min) earthquakes, 109 KB as Parquet, in `replication/dombois-2001/data/` (C03-T06) | CC BY 4.0 (the DOI's DataCite record); checked on the request's station metadata (network and station `open`, DOI named); credited in the README, specs (`x-attribution`), render records and REUSE.toml |
| Erie gallery examples (`kim2024erie`) | Replication gallery items (Erie code is MIT-licensed) | Gallery and importer tests | Data licence to verify |
| Data Sonification Archive (`lindborg2025trends`) | Corpus of 470 projects | Design-pattern reference, not a task benchmark | Not applicable (no data reuse) |

## Study datasets

When an experiment reaches `reported`, its de-identified, shareable data is registered here with a link to the archive and the consent basis for sharing.

| ID | Experiment | Contents | Archive | Licence | Consent basis |
|---|---|---|---|---|---|
| — | — | — | — | — | — |

## Ethics notes

- **Bring-your-own data.** Co-design and usage sessions let participants use their own data, because engagement drops with uninteresting data (Chart Reader). Such data stays on the participant's machine where possible, is not retained after the session unless the participant explicitly agrees, and is never published.
- **Screenshots and chart images** can contain personal data. Cloud extraction is never used on participant material ([notes/06 §7](../research/notes/06-chart-extraction-ai.md)).
- **Hearing safety.** Generators and stimulus specs cap output level; studies state calibrated playback levels.
- **Representation.** Example datasets avoid stereotyped or sensitive topics and contain no data about identifiable people.
