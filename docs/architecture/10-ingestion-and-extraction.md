# 10 · Ingestion, Chart Extraction and AI Assistance

> **Status:** Baseline v1 (2026-10-18). File ingestion A04; streams B06; exact chart extraction C01; raster C02; ML and AI D04.
> **Decision:** [ADR-0008 Offline-first extraction and AI](../decisions/0008-offline-first-extraction-and-ai.md). **Evidence:** [notes/06-chart-extraction-ai.md](../research/notes/06-chart-extraction-ai.md).

## 1. Principle: exact before estimated, and label every estimate

Many "chart images" are not really images. Office charts carry their values, web charts carry their data objects, and vector PDFs carry exact geometry. Machine-learning extraction of line charts from raster images is still weak: most models score about 18–39 RMS-F1 on the 2026 WB-ChartExtract preprint. So SONARITHM **tries exact paths first, falls back step by step, and records the provenance class of every value** ([03 §4](03-data-model.md#4-provenance-and-confidence)).

## 2. Source adapters

| Source | Crate / engine | Phase | Notes |
|---|---|---|---|
| CSV, TSV | `sonarithm-data` (csv) | A04 | Delimiter, encoding and header sniffing; locale-aware decimals (opt-in) |
| JSON, NDJSON | `sonarithm-data` | A04 | Records or columns; JSON pointer to the array |
| Parquet, Arrow IPC | `sonarithm-data` (arrow, parquet) | A04 | Preserves `snr.` metadata |
| XLSX, ODS | `sonarithm-data` (calamine) | A04 | Sheet and range selection; formulas take cached values |
| Python objects | `sonarithm-py` | A07 | pyarrow, pandas or polars via the Arrow C Data Interface |
| Functions | CURVASONA | C03 | Expression + domain; adaptive sampling |
| Streams | SONOTRACE / `sonarithm-stream` | B06 | WebSocket, MQTT, serial, OSC-in, file tail |
| Charts | PLOTSONA | C01–C02, D04 | §3 |
| SQL | Later (`sqlx`, feature-gated) | post-1.0 | Read-only queries |

**Commas in numbers (amended 2026-12-26; approved by the coordinator under the owner's delegation; F-254).** A `.` is the decimal sign, and a comma before three digits separates thousands. In a CSV file whose fields are not separated by commas, `1,234` can as well be a decimal number, so a column with such values is numbers only if it shows what its commas mean: one value such as `1,234,567`, `1,234.5` or `12.5` is enough. Otherwise the column stays text, with the warning `SNR-DATA-038`. The CSV option `decimalComma` settles it: `true` for a decimal sign, `false` for thousands ([ADR-0021](../decisions/0021-spec-v0.2.md), amendment 2026-12-26). Left out, nothing is settled. No value is better than one that is 1,000 times too large. The desktop app has no control for the option yet; it says which columns were kept as text and what to write in the file instead.

All sources have **size and time budgets** (configurable). They report what they inferred as diagnostics, and run untrusted input through fuzzed parsers.

## 3. The "bring any chart" pipeline (PLOTSONA)

```mermaid
flowchart TB
  IN[Input: file, paste, or drag] --> SNIFF{Container?}
  SNIFF -->|XLSX/PPTX/DOCX| T1A[Tier 1: Office chart XML<br/>c:numCache / c:numLit / embedded workbook]
  SNIFF -->|HTML / JSON| T1B[Tier 1: Vega, Vega-Lite,<br/>Plotly, Highcharts specs]
  SNIFF -->|SVG| T2A[Tier 2: SVG marks + tick labels<br/>→ calibration]
  SNIFF -->|PDF| T2B[Tier 2: vector drawing operators<br/>→ axis detection → calibration]
  SNIFF -->|PNG/JPG/screenshot| T3[Tier 3: raster CV<br/>axis calibration, colour masks,<br/>line/bar/point extraction]
  T2B -->|no vector content| T3
  T3 --> HUMAN[Human correction loop<br/>accessible point entry and editing]
  T3 -.optional, D04.-> T4[Tier 4: local ML<br/>tract/ort models, local VLM sidecar]
  T4 --> HUMAN
  T4 -.explicit opt-in per chart.-> T5[Tier 5: cloud VLM<br/>paid tiers only]
  T5 --> HUMAN
  T1A & T1B --> OUT[(DataBundle<br/>provenance = exact)]
  T2A & T2B --> OUT2[(DataBundle<br/>provenance = vector)]
  HUMAN --> OUT3[(DataBundle<br/>cv/ml/cloud_estimate + confidence,<br/>user_edited where corrected)]
```

| Tier | Method | Provenance | Expected quality | Phase |
|---|---|---|---|---|
| 1 | Read the data the chart was built from (Office XML caches; chart JSON) | `exact` | Lossless | C01 |
| 2 | Geometry + calibration from vector graphics (SVG, PDF operators). ChartDetective reported 78% lower error than raster digitizing | `vector` | Near-exact | C01 |
| 3 | Classical CV, re-implementing WebPlotDigitizer's *documented* workflow (calibration, colour masks, averaging window, X-step, bar and blob extraction). **WPD code is never copied** (AGPL) | `cv_estimate` + confidence | Good on clean charts; C02 target median ≤ 2% | C02 |
| 4 | Local ML: mark detection + classical calibration (better than end-to-end chart-to-table); self-consistency sampling for confidence (OneChart-style) | `ml_estimate` + confidence | Variable; benchmarked before release | D04 |
| 5 | Cloud VLM, **opt-in per chart**, paid API tiers only (no-training terms) | `cloud_estimate` + confidence | Best models strong but hallucination-prone | D04 |

### 3.1 Calibration and validation checks

- Axis calibration supports linear, log and date scales, plus polar and ternary later. Tick labels are read by OCR (Florence-2 class models in D04, classical OCR before that) **or entered by the user**. The point-entry path is fully keyboard-accessible.
- **Sanity checks** run before acceptance: monotonic tick spacing, label/scale consistency (log vs linear detection), series count against the legend, and points within the plot bounds. Failures become diagnostics, never silent fixes.
- **As built (C01-T04).** `sonarithm_plotsona::calibrate` fits a least-squares line from the scale's transform of the anchor values (identity for linear and date axes, `log10` for log axes) to drawing positions. The residual is the root-mean-square distance of the anchors from that line as a share of their position span; above 0.5 % it is reported (`SNR-ENG-325`), and values read through the axis get a confidence of 1 − 10 × residual (a convention until the C01 corpus checks it). Tick labels become anchors through `calibrate::ticks`: numbers with separators, the Unicode minus, SI suffixes (d3-format's `k`, `M`, `G`, `m`, `µ`…, and `B`), exponents and superscript powers of ten; ISO and month-name dates, and d3 multi-scale ticks where month names continue the last year tick. A label it cannot read is skipped and reported (`SNR-ENG-326`), never guessed. The checks are `check_monotonic` (an error, `SNR-ENG-322`), `check_scale` (a log axis read as linear or the reverse, from three anchors: `SNR-ENG-323`), `Calibration::check_bounds` (`SNR-ENG-324`) and the residual. `fit_auto` picks log over linear only when its residual is ten times smaller. Category axes read the nearest label within half the gap to its neighbours. Codes `SNR-ENG-320` to `326`.
- **As built (C02-T02, the raster core).** `sonarithm_plotsona::raster` decodes PNG and JPEG with the `image` crate's decoders only, after checking the size in the header against a pixel budget (50 megapixels by default) and setting the decoder's allocation limit from it, so a decompression bomb stops before its pixels exist. Transparent pixels are composited onto white. The axes are found as the lowest group of dark rows (luma below 128) whose longest dark run spans half the width, and the leftmost such group of columns; the plot area lies between them. Calibration comes from anchors the user enters in pixels (RFC-0004 §5: y down, a pixel's centre at +0.5), two or more per axis, linear, log or date, fitted by C01-T04's core; a category axis is refused. Each value read at a pixel carries the range of values half a pixel either side (`Estimate`), the uncertainty a raster cannot remove. Nothing is read by OCR (C02-T07 is deferred to D04, OD-23). The workflow follows WPD's user documentation (register CR-01); the search, thresholds and uncertainty model are SONARITHM's own.
- **As built (C02-T03, lines).** A PNG or JPEG chart is read only with a calibration (`data.source.calibration`; without one, `SNR-ENG-328`); a category x axis is now calibrated from its labels, each an anchor, their indices fitted linearly to their positions. The plot area is the calibration's `plotArea`, else the one the axis lines bound, else the box the anchors span. This is the spec path's order (and the CLI's). The desktop app's calibration dialog reads the anchors' area by default instead (C02-T10, ADR-0017), and writes it into the calibration as its `plotArea`. On the DS-007 corpus the two orders score the same (F-244, #518; RFC-0005 "Reading in the app"). `raster::colour` filters pixels by colour: foreground (pixels within a distance of the colour; Euclidean in 8-bit RGB, 70 by default) or background (pixels farther than that from it), inside box and pen masks. With no colour given, the series colours are found automatically: colours counted in buckets of 8 levels per channel, greys and paler tints of a colour already chosen skipped, and each series' threshold lowered to half its distance to the nearest grey and to the nearest other series colour (Vega's blue lies 70 from its grey axis line). `raster::lines` has the averaging window (column strips the curve's width wide, split where pixels are more than that apart, each part's closeness-weighted centre) for a continuous x, and X step at given positions (the run nearest the previous point) with natural-cubic-spline interpolation of gaps for a category x, sampled at the labels (custom independents). Each value is `cv_estimate` with a confidence: the mean colour closeness of its pixels times one minus the half-pixel uncertainty as a share of the plot's value span; interpolated values have closeness 0.5. The series' confidence is the median, and every value's goes to `__snr_conf`. Series are named `Series 1`, `Series 2`… (no legend OCR). The documentation names these algorithms and their parameters (register CR-01); how they group, choose and weight pixels is SONARITHM's design, and the spline is the textbook one (CR-07).
- **As built (C02-T04, bars and points).** Each series colour's pixels are grouped into 8-connected components (`raster::components`: two passes with a union-find, register CR-08), and the colour is classified: bars when the bars found in it that stand on (or hang from) the baseline, the row of value 0 clamped into the plot area, cover 80 % of its pixels; points when three or more components are marker-sized (2 pixels to 4 % of the plot's width) and hold half its pixels; otherwise a line (C02-T03). Bars (`raster::marks::bars`) are profiled column by column; a component with holes in its columns (hollow markers) is not a bar; columns split into bars where one is missing or the top or bottom moves by more than 1.5 pixels, so touching histogram bins of different heights separate, while touching bins of equal height stay one. The value is read at the end away from the baseline, at the pixel boundary. Markers (`raster::marks::markers`) are components within the diameter range, at their closeness-weighted centre; a larger blob with 1.5 to 6 times the median marker's area is that many touching markers, separated by k-means (Lloyd, CR-08) and given proportionally lower confidence; pieces under half the median area are fragments of one hollow marker, joined when within a marker's diameter of each other. A category x gives a bar chart, a numeric x a histogram (bin centres) or a scatter plot. CR-01 names the bar extraction with step and value tolerances and the blob detector with minimum and maximum diameters; the profiling, splitting, classification and separation are SONARITHM's design. Only vertical bars are read; horizontal bars need a category y axis.
- **As built (C02-T05, checks and confidence).** The 10 §3.1 checks run on every raster reading and only ever add diagnostics; no check changes a value. At calibration: tick values that do not change in one direction along an axis are refused (`SNR-ENG-322`); an anchor fit off by more than 0.5 % of the axis (`SNR-ENG-325`) and a scale that fits its anchors far worse than the other one, log against linear (`SNR-ENG-323`), are warnings, using C01-T04's checks. After reading: values more than 2 % of the tick span beyond the outermost anchors on a value axis are reported as extrapolated (`SNR-ENG-324`), and when the caller gives the chart's legend (`ExtractOptions::with_legend`; not yet a spec field, which would need an RFC), a different series count is reported (`SNR-ENG-329`). Each value's confidence, written to `__snr_conf`, is its colour closeness × the share of the value span half a pixel leaves certain × the calibration's confidence (1 − 10 × residual, the lower of the two value axes). It is **uncalibrated**: it ranks how sure a reading is, but it is not a probability of being right, since no study has calibrated such scores for chart extraction (notes/06 §8, Gaps). Class and confidence survive the data transforms by A04's rules (filter and sort keep each row's, an aggregate takes the lowest with the estimate class).
- **As built (C02-T08, accuracy).** The C02 harness (`accuracy::raster`) scores the raster line and bar charts of DS-007 at 1x, 1.5x and 2x and without anti-aliasing, read through anchors on the SVG's ticks: every clean render is within 0.14 % median error of the largest value (the C02 bar is 2 %), F-183. JPEG re-encodings at quality 90 and 60 are reported, not held to the bar: line charts often lose series there, because compression spreads each line colour over many shades and automatic series-colour detection splits them.
- **Human in the loop.** Estimated data opens in a correction view: a table of extracted points with confidence, and an overlay on the image. The workflow is usable by keyboard and screen reader (navigate points, hear them, edit values). Corrected values become `user_edited`.

## 4. AI assistance policy

AI features **phrase facts; they do not produce them** ([research report §LLM features](../research/research-report.md#llm-features-should-phrase-facts-not-produce-them)).

| Feature | Design | Guardrails | Phase |
|---|---|---|---|
| Descriptions L1/L2 | Computed deterministically by ECHOMETRIC | No LLM involved | C05 |
| Description L3 (trends) | An optional LLM phrases a **precomputed fact list** | Every number in the output is checked against the fact list. Unverifiable numbers are removed, and the output is labelled "AI-phrased" | D04 |
| Description L4 (interpretation) | Only on explicit request | Labelled as interpretation. Never in default summaries (A11Y-02) | D04 |
| Natural-language Q&A | The model writes a small query (restricted DSL) over the table; ECHOMETRIC executes it | Answers cite the query and the rows used. The model never reads pixels for numbers | D04 |
| Mapping suggestions | A transparent rule engine (design rules + concept table) proposes; an LLM may only rank or explain | Suggestions show the rules they rest on | D04 (rules engine from A06) |
| Chart extraction | Tiers 4–5 above | Provenance and confidence on every value | D04 |

**Runtime and licensing.** Local inference runs through tract (default, wasm-capable) or ort (opt-in, `load-dynamic`). Local VLMs run in a **llama.cpp sidecar** process, isolated from the app. Only models with Apache-2.0 or MIT weights are offered (for example Qwen2.5-VL-7B, Qwen3-VL-8B, Florence-2, DePlot). **No bundling of GPL code (ChartGemma) or BSL weights (Moondream 3).** Models are never bundled in the installer. They are downloaded on explicit request with checksums ([supply-chain policy](../engineering/supply-chain-and-licensing.md)).

**Privacy.** Cloud calls require per-action consent showing the provider, what is sent and its retention terms. The default is local-only. API keys live in the OS keychain, never in project files ([ADR-0012](../decisions/0012-privacy-and-telemetry.md)).

## 5. Accessibility of extraction

Extraction is often needed most by blind users, who received an image without data. So:

1. The extraction result is announced with its provenance mix ("146 points: 0 exact, 146 estimated, median confidence 0.82").
2. Estimated values carry an estimate qualifier in announcements at every verbosity level.
3. The correction workflow is fully keyboard- and screen-reader-operable, though some corrections are realistically easier with sighted assistance. The UI supports collaborative correction (export and import of a correction file).
4. Rendering uncertainty in sound (H-06) is experimental until the P08 study reports.

**As built (C01-T12).** The summary is one catalogue message (`chart-extraction-summary`, or `chart-extraction-summary-confidence` when values have a confidence; `chart.ftl`), so it passes the pseudo-locale check and the UI and Rust say the same words: "36 points: 0 exact, 36 calibrated, 0 estimated, median confidence 0.99". Points are counted as exact (`exact`, `user_edited`), calibrated (`vector`) or estimated (every estimate class); the median confidence is over the points that have one. The facade's `read_chart` gives the report, the sentence (`Chart::summary`) and the spec that plays the chart through its chart-type template (`Chart::spec`). `sonarithm inspect` prints them for a chart file, the Python package has `read_chart`, and the app core's open-dataset path opens chart files, putting the sentence in the reply's diagnostics as `Info` `SNR-ENG-385`. An XLSX opens as data (its cells are the chart's data); a `.json` file opens as a chart when PLOTSONA recognises one, otherwise as data.

**As built (C02-T06, corrections).** PLOTSONA's chart source applies a chart's corrections after extraction and before `transform` (RFC-0005 amendment 3): inline edits (RFC-0004 §6) or a correction file (RFC-0005), read by `sonarithm_spec::correction_file` and bound to the chart by SHA-256 and extractor (`SNR-ENG-387` otherwise, nothing applied). A point is found by its stable ID (`<series>#<index>`, or `+e<n>` for an added point) and guarded by its `was` value within 0.1 % of the axis, so a value typed from a rounded announcement still matches; an edit whose point is gone or whose guard fails is reported (`SNR-ENG-386`) and never lands elsewhere. Moved, added and retyped points become `user_edited` with no confidence in `__snr_prov` and `__snr_conf`; deleted points are removed. The extraction report counts corrected points as exact and keeps every edit with the point's value and provenance before it. In the app core, each dataset opened from a chart keeps a correction document; `corrections_apply` takes a JSON Patch on it as one undoable edit (B05-T01's history now holds spec and correction snapshots) and re-extracts the chart, never editing the table in place. `corrections_export` writes the file (notes optional; a PNG chart's image only on request, with its text, time and EXIF chunks dropped); `corrections_import` previews what a file would do, then appends the edits that apply as one undoable edit, renumbered after the session's with their `+e<n>` references rewritten, duplicates skipped and failed guards listed as conflicts (RFC-0005 §11). A project keeps each chart's document as `annotations/corrections-<dataset-id>.json`; after a reopen the corrections and their history are there and export, but stay read-only (`SNR-APP-085`) until the chart file is opened again, because the project holds the extracted table, not the chart.
