# Supply chain and licensing

> **Status:** Baseline v1 (2026-10-18). Project licence decided in [ADR-0010](../decisions/0010-licensing.md) (accepted 2026-10-18). **Owner:** Project lead.
> Related: [CI/CD](ci-cd.md) · [Release process](release-process.md) · [SECURITY.md](../../SECURITY.md) · [CONTRIBUTING.md](../../CONTRIBUTING.md#licence-of-contributions) · [Tech stack](tech-stack.md) · [Crate layout](../architecture/02-repository-and-crate-layout.md) · [Risk register](../planning/risk-register.md)

This document sets the licence policy for SONARITHM and its dependencies, models and assets, and the controls that keep the dependency supply chain auditable. Sources: [research notes 07 §4–§5](../research/notes/07-engineering-publication.md), [notes 04 §12–§14](../research/notes/04-rust-core-stack.md), [notes 06](../research/notes/06-chart-extraction-ai.md) and the [research report](../research/research-report.md#security-supply-chain-and-the-cyber-resilience-act).

## Project licence

**Decided in ADR-0010 (accepted 2026-10-18):** **`MIT OR Apache-2.0`** for all code, including the crates, the CLI, the Python bindings, the desktop app, the frontend packages and the build and CI configuration.

- Every `Cargo.toml` inherits `license = "MIT OR Apache-2.0"` from `[workspace.package]`. The repository root holds `LICENSE-MIT` and `LICENSE-APACHE`.
- **Inbound equals outbound.** Contributions are licensed under the same terms (Apache-2.0 §5), certified per commit with the **DCO**. There is no CLA.

Why this licence ([notes 07 §5](../research/notes/07-engineering-publication.md)):

- It is the Rust ecosystem norm and matches the Rust project itself, so it gives maximum compatibility (Rust API Guidelines, C-PERMISSIVE).
- Apache-2.0 contributes an explicit patent grant. MIT is kept because Apache-2.0 is incompatible with GPLv2.
- It is OSI-approved, as JOSS requires, and it lets labs, companies and other open-source projects embed SONARITHM.
- A DCO, unlike a CLA, does not deter casual academic contributors and implies no relicensing power.

Documentation, example datasets and audio stimuli are not software and are licensed separately; datasets and study stimuli use CC BY 4.0 ([crate layout §1](../architecture/02-repository-and-crate-layout.md#1-repository-tree-target)). Documentation is also licensed CC BY 4.0 (ADR-0010; open decision OD-09, closed).

## Dependency licence policy

Default builds contain only permissive dependencies ([principle P9](../architecture/01-overview.md#2-architectural-principles)). Copyleft code may appear only behind **non-default** features in leaf crates ([crate layout §3 rule 5](../architecture/02-repository-and-crate-layout.md#3-dependency-rules-enforced)). cargo-deny enforces the allowlist in CI from A01.

### Allowed

| SPDX identifier | Notes |
|---|---|
| `MIT` | |
| `Apache-2.0` | |
| `Apache-2.0 WITH LLVM-exception` | |
| `BSD-2-Clause`, `BSD-3-Clause` | |
| `ISC` | |
| `Zlib` | |
| `Unicode-3.0` | Unicode data tables |
| `BSL-1.0` | Boost Software License. Not to be confused with the Business Source License (`BUSL-1.1`), which is denied |
| `CC0-1.0` | |
| `MPL-2.0` | File-level weak copyleft. Allowed, with this condition: if the project modifies an MPL-licensed file, the modified file must be published under MPL-2.0. Known MPL-2.0 dependencies: symphonia, triple_buffer, serialport, audio_thread_priority |
| `OFL-1.1` | Fonts only (for example npm font packages) |
| `0BSD` | Everywhere. Owner decision, 2026-11-26 ([change history](#change-history)). Current users: tslib 2.8.1 (npm, shipped in the app through react-aria's @swc/helpers). No Rust crate |
| `MIT-0` | Everywhere. Owner decision, 2026-11-26. Current users: @csstools/css-syntax-patches-for-csstree 1.1.17, @csstools/selector-resolve-nested 4.0.2 and @csstools/selector-specificity 6.0.1 (npm, development-only, Stylelint). No Rust crate |
| `BlueOak-1.0.0` | **Development-only dependencies only:** tooling that never ships in the desktop app, the CLI, the Python wheel or the WASM build. Owner decision, 2026-11-26 ([change history](#change-history)). Current users, all npm development tooling: glob 14.0.6, minimatch 11.0.10, path-scurry 3.0.0, lru-cache 11.5.3, minipass 7.1.3 and @isaacs/nonrecursive-glob-match 1.1.0 |
| `Python-2.0` | **Development-only dependencies only**, as for `BlueOak-1.0.0`. Owner decision, 2026-11-26. Current user: argparse 2.0.1 (npm, development-only, through ESLint's js-yaml) |
| `PSF-2.0` | **The npm package argparse only, and only as a development-only dependency.** It never ships in the desktop app, the CLI, the Python wheel or the WASM build. Any other package under this licence needs its own owner decision. Owner decision, 2026-12-26 ([change history](#change-history)). Current user: argparse 3.0.5 (npm, development-only, through Stylelint's js-yaml) |
| `CC-BY-4.0` | **Development-only npm dependencies only**, as a data licence ([npm licence checking](#npm-licence-checking)). Current user: caniuse-lite 1.0.30001816 (browser data) |

A licence not in this table is denied until a PR adds it with a rationale. Research notes 04 §12 also listed `Unlicense`; it is not on the initial allowlist and can be added by PR if a needed dependency requires it.

### Denied

| Licence | Rule |
|---|---|
| `AGPL-*` | Never |
| `GPL-*` (any version, `-only` or `-or-later`) | Never |
| `SSPL-1.0` | Never |
| `BUSL-1.1` (Business Source License) | Never |
| `LGPL-*` | Never in default features. Allowed only in an opt-in feature of a leaf crate, through a crate-specific exception approved in a PR (for example the `mp3` feature of `sonarithm-export`) |

### Known traps

From the research. The cargo-deny allowlist catches the crates automatically; the other items are design references or model files and need human vigilance.

| Item | Licence | Where it could enter | Policy |
|---|---|---|---|
| `evalexpr` | AGPL-3.0-only since 12.0.0 (2024-10-17) | CURVASONA expressions | Banned. Use exmex behind a facade, and rhai for scripts |
| `anomaly_detection` | GPL-3.0-or-later | ECHOMETRIC detectors | Banned. Use augurs or a port of simple algorithms |
| `mp3lame-encoder` | LGPL-3.0 | MP3 export | Optional `mp3` feature only, never default |
| `oxisynth` | LGPL-2.1 | SoundFont playback (AXONOTE) | Not used. rustysynth (MIT) is the SF2 choice |
| nih-plug VST3 bindings | GPLv3 obligations | A plugin-format target | No VST3 support through nih-plug |
| ChartGemma | Code GPL-3.0 | ML chart extraction (D04) | Do not vendor or link its code. Model weights have separate terms (see [model weights](#model-weights)) |
| Moondream 3 Preview weights | Business Source License 1.1 (converts to Apache-2.0 two years after release) | Local VLM (D04) | Not bundled. Moondream 3.1 uses a custom model licence: also not bundled |
| WebPlotDigitizer | AGPL-3.0 (frontend); its cloud "AI Assist" is closed source | PLOTSONA raster digitizer (C02) | Design reference only. Re-implement from its documentation and published papers under the [clean-room procedure](#clean-room-procedure-raster-digitizer) ([ADR-0022](../decisions/0022-clean-room-raster-digitizer.md)); never read, copy, port or translate its source |
| Engauge Digitizer | GPL | Digitizer reference | Reference only, under the same [clean-room procedure](#clean-room-procedure-raster-digitizer); dormant upstream |
| midly | `Unlicense`, which is not on the allowlist (checked on crates.io, 2026-10-26) | MIDI file export (AXONOTE, C04); [02 §2](../architecture/02-repository-and-crate-layout.md#2-crate-catalogue) names it for `sonarithm-export` | Not added. The owner decides between allowing `Unlicense` and an MIT alternative ([OD-21](../planning/open-decisions.md)) |
| Highcharts | The library is not open source | Chart JSON extraction (PLOTSONA, C01) | Never used or bundled. Fixtures are options JSON written by hand from its documented format |
| OCR models (for example ocrs's) | ocrs and rten are `MIT OR Apache-2.0`; the models' own licence is not stated, and they are trained on HierText (CC BY-SA 4.0), TODO(verify) | Tick-label reading (PLOTSONA, C02) | Not bundled. OCR is deferred to D04 ([OD-23](../planning/open-decisions.md), owner decision 2026-11-28); any model follows [model weights](#model-weights) |
| Slint | GPLv3 or commercial | Native GUI | Not used (Tauri chosen, [ADR-0002](../decisions/0002-desktop-shell-tauri.md)) |
| dockview | Keyboard docking and spatial navigation are Enterprise-only | Docking UI | Not used; fixed regions with F6 cycling instead |

### Illustrative `deny.toml`

**Illustrative — created in A01.** Check key names against the cargo-deny documentation for the version pinned at the time.

```toml
# deny.toml (illustrative — created in A01)
[graph]
# Licence and ban checks run on default features. Optional copyleft features are
# checked by a separate CI job with explicit, crate-scoped exceptions.
all-features = false

[advisories]
# RustSec advisory database
yanked = "deny"
ignore = [
  # { id = "RUSTSEC-YYYY-NNNN", reason = "why, and a link to the tracking issue" },
]

[licenses]
# Anything not listed is denied (AGPL, GPL, SSPL, BUSL-1.1, LGPL in default features).
allow = [
  "MIT",
  "Apache-2.0",
  "Apache-2.0 WITH LLVM-exception",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "ISC",
  "Zlib",
  "Unicode-3.0",
  "BSL-1.0",
  "CC0-1.0",
  "MPL-2.0",
]
confidence-threshold = 0.9

# Used only by the optional-features job, never for default features:
# [[licenses.exceptions]]
# crate = "mp3lame-encoder"
# allow = ["LGPL-3.0-only"]   # use the exact SPDX expression the crate declares

[bans]
multiple-versions = "warn"
wildcards = "deny"
deny = [
  { crate = "evalexpr", reason = "AGPL-3.0 since 12.0.0; use exmex" },
  { crate = "anomaly_detection", reason = "GPL-3.0-or-later; use augurs" },
  { crate = "oxisynth", reason = "LGPL-2.1; use rustysynth" },
]

[sources]
unknown-registry = "deny"
unknown-git = "deny"
allow-registry = ["https://github.com/rust-lang/crates.io-index"]
```

### Adding a dependency

Before adding a Rust or npm dependency, check:

1. **Licence** passes `cargo deny check licenses` (*available after A01*) or the npm check.
2. **Maintenance:** recent releases, more than one maintainer where possible, and responsiveness to issues. The research found several single-maintainer or dormant crates; wrap those behind a facade.
3. **Placement:** the MSRV fits the crate's declared `rust-version`; core, compiler, engine, render and DSP crates stay `wasm32`-compatible; heavy or exotic dependencies go in leaf crates behind features.
4. **Features:** disable default features that are not needed.
5. **Significance:** a significant dependency (a runtime, framework or core algorithm) needs an ADR ([crate layout](../architecture/02-repository-and-crate-layout.md)).

## Clean-room procedure (raster digitizer)

Adopted in C02-T01 ([ADR-0022](../decisions/0022-clean-room-raster-digitizer.md), proposed). PLOTSONA's raster tier re-implements the workflow that WebPlotDigitizer (WPD) documents, without its AGPL code. The same rules cover Engauge Digitizer (GPL) and any other digitizer whose code is under a licence the [allowlist](#allowed) does not contain.

### Who may read what

| Who | May read | Must not read |
|---|---|---|
| Anyone who writes or reviews C02 raster code: the maintainer, contributors and every AI agent session | Sources of the kinds in the [sources register](../research/clean-room/raster-digitizer-sources.md): user documentation, published papers, and general image-processing references | WPD's or Engauge's source code in any form: repositories (beyond the front-page README, for licence facts only), forks, packages, archived copies, code quoted in issues, blog posts or answers, and the JavaScript the hosted WPD application serves (no browser developer tools on it) |
| Everyone working on SONARITHM | The register and SONARITHM's own design notes | Running the hosted WPD application on charts to compare behaviour (ADR-0022, option C, not allowed for now) |

AI agent sessions are told in their brief that WPD's and Engauge's code is off limits and that they work only from the register. A session never fetches those repositories' source files.

### How sources are recorded

1. Before a PR cites a source, it is in the [register](../research/clean-room/raster-digitizer-sources.md) with an ID (`CR-nn`), its link, its kind, what it may inform and when it was read. A new source is added in the same PR that first uses it.
2. Readers are recorded by GitHub handle or as "agent session", never by name (ADR-0012).
3. Licence and status pages are `licence-fact` entries and cannot be cited for code.

### What each C02 PR states

Every PR that adds or changes raster code (C02-T02 to C02-T05, C02-T08, and any later raster change) fills in the template's **Clean-room sources** line: the register IDs it used, and the statement that the author did not read WPD's or Engauge's source. Docs-only PRs write "N/A".

### How reviewers check it

- Every cited ID is in the register, and every entry cited for code has the kind `user-docs`, `paper` or `reference`.
- Each algorithm in the PR is explained in the PR or in rustdoc in SONARITHM's own words, with the register ID for the documented behaviour it follows and a note on what we designed ourselves (thresholds, tie-breaks, interpolation) where the source is silent.
- Names, comments and structure come from SONARITHM's design and the documentation's vocabulary, not from another code base: no identifiers, comments, file layout or constants that the cited sources do not explain. An unexplained constant is a review question.
- Large blocks that look translated from JavaScript or C++ idioms rather than written for the crate are a review question.

### After an exposure

If someone working on C02 sees WPD's or Engauge's source (for example by following a link), they stop work on the affected part and record what they saw in the register's **Exposures** table. Code they wrote for that part after the exposure is not merged; a session that was not exposed re-implements it from the register. Code merged before the exposure stays, with a note in the table.

## Stage C dependency candidates

Licence checks for crates a Stage C phase plans to add, recorded before the phase's code (implementation plan §4.1). The licences are those declared on crates.io for the version named, checked on the date given. Adding the crate still needs `cargo deny check` to pass on the full dependency tree in the PR that adds it.

### C01: PLOTSONA's parsers and corpus tools (C01-T02, checked 2026-10-26)

Versions and licences are those crates.io and PyPI declared on 2026-10-26. `sonarithm-plotsona` is an engine crate, so a runtime dependency must also build for `wasm32-unknown-unknown` and fit the core MSRV (1.88), and every parser it uses reads untrusted files ([12 §6](../architecture/12-cross-cutting-concerns.md#6-security-and-threat-model)).

**Runtime candidates (`sonarithm-plotsona`)**

| Crate | Version | Licence | MSRV | Decision |
|---|---|---|---|---|
| `zip` | 9.0.5 (in the lockfile through calamine; 9.1.0 is current) | `MIT` | 1.88 | **Use** for the XLSX, PPTX and DOCX containers, with default features off and only Deflate decompression (`deflate-flate2-zlib-rs`): no AES, bzip2, LZMA, zstd or C code. PLOTSONA checks entry counts, declared sizes and the compression ratio before it inflates anything, and reads through a size cap |
| `roxmltree` | 0.21.2 | `MIT OR Apache-2.0` | 1.60 | **Use** for Office chart XML and SVG. Its only dependency is `memchr`; it refuses a DTD unless asked (`allow_dtd` is off by default), so there are no entities to expand and no external references to resolve, and it has a node limit |
| `quick-xml` | 0.42.0 (in the lockfile through calamine) | `MIT` | 1.86 | Not used directly: a streaming reader is not needed for chart parts, and one XML parser for both tiers keeps the fuzzing surface small |
| `svgtypes` | 0.16.1 | `Apache-2.0 OR MIT` | 1.85 | **Use** for SVG path data, transforms, lengths and colours. Brings `kurbo` 0.13.1 (`Apache-2.0 OR MIT`), `euclid` 0.22.14 (`MIT OR Apache-2.0`, through kurbo) and `siphasher` (`MIT OR Apache-2.0`); added in C01-T07 |
| `usvg` | 0.49.0 | `Apache-2.0 OR MIT` | 1.85 | Not used at run time: it builds a full rendering tree with font loading and image decoding, far more than mark geometry and tick text need. Dev-only through `resvg` (below) |
| `lopdf` | 0.46.0 | `MIT` | 1.88 | Not used: its non-optional dependencies include `aes`, `cbc`, `md-5`, `rand`, `getrandom` (which needs a `wasm_js` feature on `wasm32-unknown-unknown`) and `log`, mostly for decryption, which PLOTSONA refuses anyway |
| `hayro-syntax` | 0.8.0 | `Apache-2.0 OR MIT` | **1.92** | Not used now: its MSRV is above the core MSRV (1.88). Revisit when the MSRV moves; it would replace PLOTSONA's own reader |
| PLOTSONA's own PDF object reader | — | `MIT OR Apache-2.0` (ours) | 1.88 | **Use:** objects (found by scanning, not through the cross-reference table), object streams, and the `FlateDecode`, `ASCIIHexDecode` and `ASCII85Decode` filters, with object-count, depth, stream-size and operator budgets and a fuzz target (C01-T08). Encrypted PDFs are refused with a diagnostic |
| `flate2` | 1.1.10 (in the lockfile) | `MIT OR Apache-2.0` | 1.67 | **Use** for `FlateDecode` PDF streams, through the pure-Rust backend already in the tree |
| `calamine` | 0.39.0 (in the lockfile; RUSTSEC-2026-0628 fixed, [ADR-0034](../decisions/0034-msrv-1-89.md)) | `MIT` | 1.89 | **Use** through `sonarithm-data`'s `xlsx` feature for an Office chart's embedded workbook. Optional in PLOTSONA, so its `wasm32` build keeps the caches-only path |
| `serde_json` | 1.0.154 (in the lockfile) | `MIT OR Apache-2.0` | 1.71 | **Use** for Vega, Vega-Lite, Plotly and Highcharts JSON |
| `html5ever`, `tl` | 0.40.1, 0.7.8 | `MIT OR Apache-2.0`, `MIT` | 1.85, none declared | Not used: PLOTSONA only needs the text of `<script>` blocks in a local HTML file, which a small scanner finds without building a DOM. No script runs ([OD-25](../planning/open-decisions.md#closed-decisions)) |

**Dev-only corpus tools (C01-T11, C02-T08).** Never shipped and never a runtime dependency; they generate chart files with known data, and the files they produce are committed with their ground truth.

| Tool | Version | Licence | Decision |
|---|---|---|---|
| `rust_xlsxwriter` (Rust) | 0.101.0 | `MIT OR Apache-2.0` | Allowed as a dev-dependency or generator tool |
| XlsxWriter (Python) | 3.3.0 | `BSD-2-Clause` | Allowed |
| openpyxl (Python) | 3.1.5 | `MIT` | Allowed |
| python-pptx | 1.0.2 | `MIT` | Allowed |
| python-docx | 1.2.0 | `MIT` | Allowed |
| plotly (Python) | 7.1.0 | `MIT` | Allowed (figure JSON and static images) |
| Kaleido | 1.5.0 | `MIT` (declared in the licence text, no SPDX field) | Allowed; it drives a locally installed Chrome, so it runs only on a developer machine |
| vl-convert-python | 1.9.0.post1 | `BSD-3-Clause` | Allowed (Vega-Lite to SVG and PDF) |
| `resvg` | 0.49.0 | `Apache-2.0 OR MIT` | Allowed (SVG to raster for C02) |
| `svg2pdf` | 0.13.0 | `MIT OR Apache-2.0` | Allowed (SVG to vector PDF) |

No candidate needs a licence outside the allowlist, so C01 files no open decision. The Stage C traps (midly, Highcharts, OCR models) are in [Known traps](#known-traps). Generated corpus charts use CC BY 4.0 or CC0 data, recorded in [datasets.md](../research-paper/datasets.md).

### C02: raster image crates

Checked on crates.io on 2026-10-26.

| Crate | Version | Licence | MSRV | Decision |
|---|---|---|---|---|
| image | 0.25.10 | MIT OR Apache-2.0 | 1.88 | Allowed. Add with `default-features = false` and only the decoders C02 needs (`png`, `jpeg`); the default set includes AVIF encoding through ravif and rav1e, EXR and rayon, which C02 does not need |
| imageproc | 0.27.0 | MIT | 1.87 | Allowed. Add with `default-features = false` (its defaults add text drawing, FFT and rayon) |

Transitive crates reached by those features, with their declared licences: png (MIT OR Apache-2.0), zune-jpeg (MIT OR Apache-2.0 OR Zlib), zune-core (MIT OR Apache-2.0 OR Zlib), moxcms (BSD-3-Clause OR Apache-2.0), bytemuck (Zlib OR Apache-2.0 OR MIT), byteorder-lite (Unlicense OR MIT), num-traits (MIT OR Apache-2.0), nalgebra (Apache-2.0), approx (Apache-2.0), num (MIT OR Apache-2.0), itertools (MIT OR Apache-2.0), getrandom (MIT OR Apache-2.0), rand and rand_distr (MIT OR Apache-2.0). All are allowed; the `Unlicense OR MIT` choice passes through MIT. Crates that only optional features reach and C02 leaves off: ravif (BSD-3-Clause) and rav1e (BSD-2-Clause), exr (BSD-3-Clause), dav1d (MIT, links the C library libdav1d), mp4parse (MPL-2.0), ab_glyph (Apache-2.0), rustdct (MIT OR Apache-2.0).

Notes for C02-T02, which adds them:

- imageproc depends on getrandom when built for `wasm32`. Whether the engine crate still builds for `wasm32-unknown-unknown` without extra configuration is TODO(verify) with `cargo xtask wasm-check` when the crate is added. C02-T02 added `image` only (PNG and JPEG decoders), and `sonarithm-plotsona` builds for `wasm32-unknown-unknown` with it; imageproc is not needed yet.
- imageproc functions that draw random numbers are not used, or are seeded from the spec seed (AGENTS.md rule 3).
- Decoding limits (decompression bombs) are set through image's own limits API, checked in C02-T02's tests (`raster::tests::bombs_fail_within_budget`), after PLOTSONA checks the header's size against its pixel budget.

### C03: CURVASONA crates (C03-T01, checked 2026-10-31)

Checked with `cargo info` against crates.io on 2026-10-31. `sonarithm-curvasona` is an engine crate: it builds for `wasm32-unknown-unknown` and fits the core MSRV (1.88), and a function source's expression is untrusted input ([12 §6](../architecture/12-cross-cutting-concerns.md#6-security-and-threat-model)).

| Crate | Version | Licence | MSRV | For | Decision |
|---|---|---|---|---|---|
| exmex | 0.22.0 | MIT OR Apache-2.0 | 1.80.1 | Expression evaluation behind CURVASONA's `expr` facade (C03-T01) | **Use** with default features off. Its `partial` feature (symbolic derivatives) was used in C03-T01 and dropped in C03-T03, because it overflows the stack on allowed input (F-192); CURVASONA differentiates on its own tree. Its dependencies, regex and smallvec, are already in the lockfile, so it adds no other crate. Single maintainer (tech-stack: Trial), hence the facade: CURVASONA parses the expression itself and hands exmex only a fully parenthesized form |
| rubato | 5.0.1 | MIT OR Apache-2.0 | 1.87 | Resampling in the audifier voice (C03-T05) | Allowed; added by C03-T05, not T01. New transitive crates: audioadapter 5.0.0 and audioadapter-buffers 5.2.0 (MIT OR Apache-2.0), visibility 0.1.1 (Zlib OR MIT OR Apache-2.0), windowfunctions 0.1.1 (MIT); through the default `fft_resampler` feature also realfft 3.5.1 (MIT), rustfft 6.4.1, primal-check 0.3.4, strength_reduce 0.2.4 and transpose 0.2.3 (all MIT OR Apache-2.0). num-traits, num-integer and num-complex are already in the lockfile |
| evalexpr | ≥ 12.0.0 | AGPL-3.0-only | — | — | **Banned** in `deny.toml` (see [Known traps](#known-traps)). A branch that adds it fails `cargo deny check bans` (checked in C03-T01) |

No candidate needs a licence outside the allowlist, so C03 files no open decision.

### C04: AXONOTE crates

Checked on crates.io on 2026-10-26 (C04-T01). Where the crates go is in [02 §2](../architecture/02-repository-and-crate-layout.md#2-crate-catalogue): the engine crate `sonarithm-axonote` stays pure and builds for `wasm32`; live MIDI and the OSC socket live in the leaf crate `sonarithm-axonote-live`.

| Crate | Version | Licence | Last release | For | Placement | Decision |
|---|---|---|---|---|---|---|
| rustysynth | 1.3.8 | MIT | 2026-10-20 | SoundFont (SF2) playback (C04-T04) | `sonarithm-axonote` | Allowed. No dependencies. Its loader is fuzzed (C04-T04) because SF2 files are untrusted input |
| midir | 0.11.2 | MIT | 2026-11-25 | Live MIDI output (C04-T06) | `sonarithm-axonote-live`, feature `midi` | Allowed. Per-OS dependencies: alsa (Apache-2.0/MIT) and alsa-sys (MIT) on Linux, coremidi (MIT) on macOS, windows (MIT OR Apache-2.0) and parking_lot (MIT OR Apache-2.0) on Windows, log (MIT OR Apache-2.0); jack-sys (MIT OR Apache-2.0) only through its optional JACK feature, which stays off. On Android only (recorded in C04-T06, 2026-12-10): jni-min-helper 0.4.7 (MIT OR Apache-2.0), android-build 0.1.4 (MIT), java-locator 0.1.10 (MIT/Apache-2.0), dlopen2 0.9.0 (MIT) and process_path 0.1.4 (MIT/Apache-2.0); `cargo deny check licenses` accepts them. Pinned `=0.11.2`, the reviewed version: against 0.11.1 its source changes only the Android backend and adds the optional `winmidi2` feature, which stays off (2026-12-26) |
| rosc | 0.11.4 | MIT/Apache-2.0 | 2025-03-23 | OSC message encoding (C04-T06) | `sonarithm-axonote` (encoding only; no sockets) | Allowed. Already in the workspace: `sonarithm-stream`'s default `osc` feature uses this version for OSC input, so `cargo deny check` on `main` already accepts it, including its old `MIT/Apache-2.0` licence form. Dependencies byteorder (Unlicense OR MIT) and nom (MIT). MSRV 1.67.1 |
| midly | 0.5.3 | Unlicense | 2023-01-01 | Standard MIDI File writing (C04-T05) | `sonarithm-axonote` | **Not added: `Unlicense` is not on the allowlist. Owner decision [OD-21](../planning/open-decisions.md)** |

Other Standard MIDI File candidates, for OD-21 (facts only; checked the same day):

| Crate | Version | Licence | Last release | What it offers | Notes |
|---|---|---|---|---|---|
| midi-msg | 0.9.0 | MIT | 2026-05-08 | MIDI 1.0 messages; a default `file` feature that its README describes as Standard MIDI File support | Dependencies micromath (Apache-2.0 OR MIT) and, through default features, bstr (MIT OR Apache-2.0), strum (MIT) and log. Whether it **writes** SMF files, not only reads them, is TODO(verify) |
| wmidi | 4.0.11 | MIT | 2026-04-19 | MIDI messages only | No file reading or writing; a writer for the file framing would be ours |
| augmented-midi | 1.8.0 | MIT | 2024-08-26 | Describes itself as an "experimental MIDI file/event parser" | Dependencies nom (MIT), cookie-factory (MIT), audio-processor-traits (MIT). Experimental by its own description |
| midi-reader-writer | 0.1.3 | MIT OR Apache-2.0 | 2025-05-12 | Conversions around midly | Depends on midly, so it does not avoid `Unlicense` |
| nodi | 1.0.3 | MIT | 2025-01-01 | MIDI file playback | Depends on midly, so it does not avoid `Unlicense` |

Notes for the C04 tasks that add these crates:

- On Linux, midir (through alsa-sys) links the system ALSA library at run time, as cpal already does for audio (the alsa crate is already in `Cargo.lock` through cpal). That C library is not a Cargo dependency, so cargo-deny does not see it; its licence (LGPL-2.1 for alsa-lib, TODO(verify)) is met by dynamic linking to the system copy, which SONARITHM does not ship.
- The SMF writer produces bytes in `sonarithm-axonote` whatever library OD-21 chooses; `sonarithm-export` or the app writes them to disk. A round-trip test needs a reader too: with options (b) or (c) of OD-21 that reader is a dev-dependency under an allowed licence.

### Owner decisions for C04

These are the owner's ([HP-18](../planning/implementation-plan.md#43-owner-and-human-paced-items)); sessions do not resolve them. The options are stated without a recommendation.

| Decision | Options | What each means |
|---|---|---|
| [OD-21](../planning/open-decisions.md): Standard MIDI File library | (a) Add `Unlicense` to the allowlist and use midly | One PR changes `deny.toml` and this policy with a rationale. `Unlicense` is OSI-approved; whether it was left off the initial list for a reason is not recorded (notes 04 §12 listed it). midly's last release is 2023-01-01 |
| | (b) An MIT library | midi-msg if it writes files (TODO(verify)); otherwise wmidi for messages plus a small file writer of our own. Policy unchanged |
| | (c) SONARITHM's own minimal SMF writer | The format is small (header chunk, track chunks, variable-length delta times). More code to own and test; policy unchanged |
| [OD-22](../planning/open-decisions.md): bundle a General MIDI SoundFont | (a) Bundle none | Users load their own SF2 files; tests use a self-made or CC0 fixture. SDR-29's presets need no SoundFont |
| | (b) Bundle one whose licence allows redistribution | The file's licence and source are recorded under [Assets](#assets); installer size grows (PB-12 is ≤ 40 MB) by the file's size |
| | (c) A small self-made SoundFont under CC0 | No third-party licence; making and checking it is owner or contributor time; quality is whatever is made |

C04-T04 (SoundFont playback) does not wait for OD-22: it works with user-supplied files. C04-T05 (MIDI files) waits for OD-21.

## npm licence checking

The frontend workspace (pnpm) uses the same allowlist, plus `OFL-1.1` for font packages.

- The `ci / licenses-npm` job lists every package of the workspace with `pnpm -r licenses list --json`, and the shipped ones with `--prod`. `.github/scripts/npm_licences.py` (Python standard library only) checks each package's SPDX expression and fails on any package whose licence is not allowed for how it is used. In an expression, `OR` needs one allowed side and `AND` needs both. A licence pnpm cannot read (`Unknown`, `SEE LICENSE IN …`) fails.
- **Shipped packages** (the desktop app's bundle) may use the [allowed](#allowed) licences without a development-only restriction. The script reads them from `deny.toml` and adds `OFL-1.1`, and a test checks that the table above lists each one.
- **Development-only packages** (build, test and lint tooling that is never shipped) may also use `BlueOak-1.0.0`, `Python-2.0` and the data licence `CC-BY-4.0`. They are still denied AGPL, GPL and SSPL.
- **One package has its own exception:** argparse may use `PSF-2.0` while it is development-only. The script names the package (`DEV_ONLY_PACKAGES`), so the same licence on any other package fails, and so does argparse if it ever ships. Tests cover both.
- The npm licence report feeds the third-party notices.

## Model weights

Applies from D04 (ML extraction and AI assist) ([notes 06](../research/notes/06-chart-extraction-ai.md)).

- **Bundled or redistributed** models must carry Apache-2.0, MIT or a similarly permissive OSI licence. The roadmap restricts the local VLM sidecar to Apache- and MIT-licensed models.
- Models under **Gemma terms, BSL or other custom model licences are never bundled.** If supported at all, the user downloads them explicitly, and the licence is shown and accepted first.
- **GPL-licensed model code is never linked** into SONARITHM.
- Each supported model is recorded in a model manifest: name, version, source URL, licence, SHA-256 and model card link. The download is verified against the hash.
- Model use is local by default. Cloud extraction is opt-in per chart ([ADR-0012](../decisions/0012-privacy-and-telemetry.md)).

## Assets

| Asset | Licence | Obligations |
|---|---|---|
| Fonts (IBM Plex Sans and Mono) | `OFL-1.1` | Ship the licence and copyright notice with the fonts; do not sell the fonts alone; check the Reserved Font Name clause before shipping modified or subset files. Since B02-T02, IBM's unmodified WOFF2 files and licence file are in `packages/ui/fonts/`, the only `OFL-1.1` files in `REUSE.toml`; tests check their upstream SHA-256. IBM's npm packages are not dependencies: their `postinstall` script sends telemetry to IBM ([F-133](../research-paper/findings-log.md)) |
| Icons (Lucide) | `ISC`; icons derived from Feather are also `MIT` | Include both the Lucide ISC notice and the Feather MIT notice in the app's About → Licenses view and the third-party notices ([lucide.dev/license](https://lucide.dev/license)) |
| Example datasets (`examples/`) | CC BY 4.0, separately from code | A per-dataset source and attribution file; no personal data |
| Colormaps viridis and magma (`@sonarithm/viz`, B04-T01) | `CC0-1.0` (Smith, van der Walt and Firing, [BIDS/colormap](https://github.com/BIDS/colormap)) | None required. The authors ask for credit, given in the source file and the third-party notices |
| Colormap cividis (`@sonarithm/viz`, B04-T02) | `CC0-1.0`: the article's dedication (Nuñez, Anderton and Renslow, *PLOS ONE* 2018, [doi:10.1371/journal.pone.0199239](https://doi.org/10.1371/journal.pone.0199239)); the table is its S2 file, SHA-256 `b7f72c98…5fd4d` ([OD-29](../planning/open-decisions.md)) | None required. Credit the authors and the DOI in the source file and the third-party notices. The S2 file has no notice of its own, TODO(verify). Not matplotlib's table (matplotlib licence) |
| Earcons and instrument samples (`assets/`) | Self-made, `CC0-1.0` or CC BY | Record source and licence for each file |
| SoundFonts (AXONOTE) | Varies by file | Check each file's licence before bundling |
| HRTF datasets (SOFA, D03) | Varies by database | Check each database's licence before bundling |
| Research stimuli | CC BY 4.0 or CC0 | Licensed separately from code ([notes 07 §5](../research/notes/07-engineering-publication.md)) |

## REUSE and SPDX headers

Adopted in A01-T13, following the [REUSE specification](https://reuse.software/spec/):

- Source files carry `SPDX-License-Identifier: MIT OR Apache-2.0` and `SPDX-FileCopyrightText: 2026 SONARITHM contributors` headers. The copyright-holder wording is fixed in ADR-0010.
- Licence texts live in `LICENSES/`. `REUSE.toml` annotates files that cannot carry headers in bulk: generated `schemas/`, golden audio, snapshots, fonts, icons and datasets.
- The root `LICENSE-MIT` and `LICENSE-APACHE` files stay for GitHub's licence detection and are annotated in `REUSE.toml`.
- `reuse lint` runs in CI.

## Third-party notices

- **Rust:** generated with `cargo-about` from the dependency graph.
- **npm:** generated from the pnpm licence report (B01 onward).
- **Fonts and icons:** the OFL texts and the Lucide ISC and Feather MIT notices. The font notices are generated into `@sonarithm/ui/licenses.json` (B02-T02).
- **Desktop bundles:** `desktop-nightly.yml` makes one page of the Rust crates, the shipped npm packages, the fonts and the WebView2 loader (`desktop_release.py notices`), and each bundle installs it beside the app. A view in the app (About → Licenses) and notices in the Python wheels are planned, not built.
- The notices ship with the desktop bundles and the CLI binaries, and are attached to each desktop release. They are regenerated in every release (see the [release checklist](release-process.md#release-checklist)).

## Release tools

The release workflows run these tools as CI binaries; none is a dependency of a SONARITHM crate or of the Python package. Licences checked on crates.io on 2026-10-21.

| Tool | Version | Licence | Used in |
|---|---|---|---|
| release-plz (embeds git-cliff for the changelog) | 0.3.172, the glibc build, downloaded and checked against its SHA-256 in every job (not `release-plz/action`, whose cargo-binstall is GPL-3.0: [OD-14](../planning/open-decisions.md)) | MIT OR Apache-2.0 | `release-plz.yml` |
| release-plz/git-config (GitHub Action) | v0.1.2 | Apache-2.0 | `release-plz.yml` `release-pr` and `release` jobs: sets the git user from the token |
| git-cliff | 2.14 (through release-plz) | MIT OR Apache-2.0 (relicensed from GPL-3.0 in 2023, so the GPL caution that applied earlier no longer does) | `release-plz.yml` |
| cargo-semver-checks | 0.51 (install-action; run by release-plz) | Apache-2.0 OR MIT | `release-plz.yml` `release-pr` job |
| maturin | 1.15 | MIT OR Apache-2.0 | `release-build.yml`, build backend in `bindings/python/pyproject.toml` |
| cargo-auditable | 0.7 | MIT OR Apache-2.0 | `release-build.yml`, `desktop-nightly.yml` |
| cargo-cyclonedx | 0.5 | Apache-2.0 | `release-build.yml` |
| cargo-about | latest through install-action | MIT OR Apache-2.0 | `release-build.yml`, `desktop-nightly.yml` (`about.toml`, `about.hbs`) |

## SBOM, auditable binaries and provenance

| Control | Tool | Applies to | From |
|---|---|---|---|
| SBOM (CycloneDX 1.5) | `cargo-cyclonedx` for the CLI and the desktop host; `pnpm sbom`, which is part of pnpm, for the desktop UI. The wheels carry theirs inside (PEP 770) | CLI, Python extension, desktop app | First binary release (A07); desktop and wheels from C06-T04 |
| Auditable binaries | `cargo auditable build` embeds the dependency tree so that cargo-audit, Trivy, Syft/Grype and osv-scanner can audit shipped binaries. For the desktop app, `tauri build --runner .github/scripts/cargo-auditable-runner` (on Windows with `.cmd`); tauri-action takes the option in `args` | CLI and desktop binaries | A07 (CLI); C06-T04 (desktop, in the nightly bundles) |
| Build provenance | `actions/attest-build-provenance` (SLSA provenance signed with Sigstore; verify with `gh attestation verify`) | Every released binary, wheel, installer and SBOM | A07 |
| Immutable releases | GitHub repository setting | Stable releases | C06, or the first stable release |

**SLSA.** GitHub artifact attestations reach SLSA Build Level 2, and Level 3 when built with reusable workflows ([notes 07 §4](../research/notes/07-engineering-publication.md)). The CLI, the SBOMs and the Python package are built and attested by the reusable workflow `release-build.yml` (C06-T04), so releases from then on have Build L3. The desktop bundles join with C06-T03; until then the nightly attests them itself, which is Build L2. SLSA v1.2's Source Track is assessed later.

**To verify a file**, name the workflow that signed it. A file that any other workflow attested is then refused:

```bash
gh attestation verify FILE --repo DuhItzAniket/SONARITHM --signer-workflow DuhItzAniket/SONARITHM/.github/workflows/release-build.yml
```

For a desktop bundle the signer is `…/.github/workflows/desktop-nightly.yml`, also on a preview's release page: `release-desktop.yml` calls that workflow and checks its name before it makes the draft. For releases before C06-T04, `--repo` alone is enough.

**How the SBOMs are checked** (`.github/scripts/release_files.py`; a failure stops the release build):

- **CLI:** the SBOM names every package that is linked into the binary, by the dependency tree that `cargo auditable` put there.
- **Desktop UI:** the SBOM names exactly the packages that `pnpm licenses` reports as shipped, and our own. It also names every npm package whose code is in the bundle. For that, the UI is built with source maps, and each module in them is traced to the `package.json` it belongs to. The reverse does not hold: on 2026-12-27, 31 of the 38 packages had code in the bundle, because the bundler leaves out what is not used.
- **No path or user name gets in.** cargo-cyclonedx names our own crates by the path of the checkout (`path+file:///home/…`). `release_files.py clean` makes these names relative to the repository, and every SBOM that is then read, also those in the wheels, is refused if any text in it holds an absolute path. maturin's own SBOM has the same paths and is written straight into the wheel, so it is turned off (`bindings/python/pyproject.toml`), and the release build adds a cleaned one.

**What the SBOMs leave out.** They list packages. Vite adds a few lines of its own code, which load the parts of the bundle; no source map shows them, and the SBOM does not list Vite. Styles are not in the source maps either; the only package whose styles are used is uPlot, which is listed. The IBM Plex fonts in the desktop UI are files of this repository, not packages; their licences are in the [third-party notices](#third-party-notices). The host's SBOM covers every target Cargo knows, so it lists more than one platform's app contains; the dependency tree in the binary is exact.

## Advisories and audits

- **cargo-deny advisories** (RustSec) run on every PR and daily on `main` (`nightly.yml`), because new advisories appear without code changes. Ignoring an advisory needs an entry in `deny.toml` with a reason and a tracking issue.
- **cargo-audit** can scan released binaries built with `cargo auditable`.
- **Dependabot security alerts** cover cargo, npm, pip and github-actions.
- **cargo-vet: assess.** cargo-vet records human audits of dependencies and imports audits from other organisations. The cost and benefit for a small team is assessed during C06 hardening and recorded in an ADR.

### Unsound crates that cargo-deny does not report

RustSec marks some advisories `unsound`: a safe function can break memory safety if it is used in a certain way. By default cargo-deny reports these only for crates that we name in a `Cargo.toml` ourselves. The Scorecard's "Vulnerabilities" alert on GitHub lists all of them. To see them here, run cargo-deny with a copy of `deny.toml` that has `unsound = "all"` under `[advisories]`.

**heapless 0.8.0** (checked on 2026-12-28, advisories of 2026-12-27). It comes only through the FLAC encoder, `flacenc` 0.5.1 in `sonarithm-export`, so it is in the desktop app, the command line tool and the Python package. `flacenc` uses one of its types, `heapless::Vec`, and puts only plain numbers in it (`f64`, `f32`, `i32`, `u8`). **None of the nine advisories reaches us:**

| Advisory | What is affected | Why it does not reach us |
|---|---|---|
| RUSTSEC-2026-0574 | `SortedLinkedList`, `FindMutView::pop` | Type not used |
| RUSTSEC-2026-0575 | `Spsc::peek` | Type not used |
| RUSTSEC-2026-0576 | `IndexMap::truncate` | Type not used |
| RUSTSEC-2026-0577 | A panic while values are dropped, in `Deque`, `HistoryBuf`, `IndexMap` and the iterator that takes over a `Vec` | Only the last could concern us, and dropping a number runs no code that could panic |
| RUSTSEC-2026-0578 | `SortedLinkedList::zeroize` | Type not used |
| RUSTSEC-2026-0579 | `Deque::try_from`, from 0.9.2 on | Type not used, and 0.8.0 does not have it |
| RUSTSEC-2026-0580 | The memory pools | Not used |
| RUSTSEC-2026-0581 | `Deque::make_contiguous` | Type not used |
| RUSTSEC-2026-0582 | `IndexMap::insert` with 65,535 elements | Type not used |

Read in the source of `flacenc` 0.5.1, not tested. Read it again when `flacenc` changes its version or RustSec adds an advisory on heapless.

| Update to make | Waits for | Then |
|---|---|---|
| heapless to 0.9.4, where all nine are repaired | A `flacenc` that takes it: 0.5.1, the newest (2025-12-18), asks for `^0.8.0`, so Dependabot cannot do it. Look before v0.5.0-beta. If there is none, propose it to `flacenc`; opening an issue or a pull request there is the owner's decision | Remove this part |

The others are not in the desktop app for Windows and macOS: `glib` 0.18 is in Linux builds only, through Tauri's GTK bindings (RUSTSEC-2024-0429, [#514](https://github.com/DuhItzAniket/SONARITHM/issues/514)), and `rustix` 1.1.5 (RUSTSEC-2026-0486) on Linux and macOS, through crossterm (the command line tool) and tempfile. Neither calls the functions for extended attributes that the advisory names. `tao` (RUSTSEC-2026-0717) is repaired in the version we ship; only a spike has the older one.

## Dependency updates: Dependabot or Renovate

The roadmap leaves the choice open for A01. Both satisfy the Scorecard Dependency-Update-Tool check.

| | Dependabot | Renovate |
|---|---|---|
| Setup | Native to GitHub; `.github/dependabot.yml` | GitHub App or self-hosted; `renovate.json` |
| Ecosystems needed (cargo, npm, pip, github-actions with SHA pins) | Yes | Yes |
| Grouping, schedules | Groups and schedules | More configurable grouping, schedules and presets |
| Lockfile maintenance | Limited | Built in |

**Recommendation:** start with **Dependabot** in A01 for the simplest setup: grouped weekly updates per ecosystem, the `dependencies` label and the `deps` commit scope. Switch to Renovate if grouping or lockfile maintenance becomes a burden; record the switch in an ADR.

## OpenSSF Scorecard and Best Practices

Targets ([notes 07 §4](../research/notes/07-engineering-publication.md)):

| Target | When |
|---|---|
| Scorecard workflow running, badge in the README | A01 |
| Scorecard score of 7 or more | Within 3 months of the repository going public |
| OpenSSF Best Practices badge "passing" and OSPS Baseline level 1 (baseline-1) | First public release (A07) |
| OSPS Baseline level 2 | When the project has at least two maintainers |

The OSPS Baseline has 41 requirements across three maturity levels. Compliance is point-in-time and must cite a specific Baseline version.

How the main Scorecard checks are met:

| Check (risk) | Control |
|---|---|
| Dangerous-Workflow (Critical), Token-Permissions (High), Pinned-Dependencies (Medium) | [Hardening rules](ci-cd.md#hardening-rules) |
| Branch-Protection (High) | `main` ruleset ([git workflow](git-workflow.md#trunk-based-development)) |
| Code-Review (High) | One approval; limited while there is a single maintainer ([interim rule](git-workflow.md#review-rules)) |
| Dependency-Update-Tool (High) | Dependabot |
| Signed-Releases (High) | Build-provenance attestations |
| Vulnerabilities (High) | cargo-deny advisories, Dependabot alerts |
| Maintained (High) | Regular activity; triage targets in CONTRIBUTING |
| SAST (Medium) | CodeQL |
| Fuzzing (Medium) | cargo-fuzz on the spec parser and importers (A03), proptest |
| SBOM (Medium) | CycloneDX SBOM on releases |
| Security-Policy (Medium) | [SECURITY.md](../../SECURITY.md) |
| Packaging (Medium) | Publishing workflows |
| Binary-Artifacts (High) | No compiled binaries committed |
| License (Low) | Licence files after ADR-0010 |
| CII-Best-Practices (Low) | Best Practices badge |

## Secrets

- Secret scanning and **repository-level push protection** are enabled in A01. Push protection for users is on by default on GitHub, but repository-level push protection is not.
- Secrets exist only in protected environments ([CI/CD](ci-cd.md#hardening-rules)). `.gitignore` excludes common key and certificate files.

## EU Cyber Resilience Act

Not legal advice. Based on [notes 07 §4](../research/notes/07-engineering-publication.md), which flags that sources disagree on when steward obligations apply.

| Date | Milestone |
|---|---|
| 11 June 2026 | Provisions on conformity assessment bodies apply |
| 27 July 2026 | First Commission guidance published (scope, support periods, reporting) |
| 11 September 2026 | Manufacturer reporting obligations (Art. 14) apply: early warning within 24 hours, notification within 72 hours, through ENISA's Single Reporting Platform |
| 11 December 2027 | The CRA applies in full |

**Position.** SONARITHM is non-commercial and has no legal entity, so it is most likely neither a manufacturer nor an open-source software steward. A steward is a legal person that systematically supports open-source products intended for commercial activities. Companies that ship SONARITHM in commercial products become manufacturers themselves, and they will ask the project for SBOMs and a security contact.

**What SONARITHM does now** (steward-style basics, low cost):

- A documented security policy with a single point of contact and vulnerability handling ([SECURITY.md](../../SECURITY.md)).
- A support-period statement (SECURITY.md; post-1.0 policy at C06).
- SBOMs and build provenance for released binaries.
- Secure development: hardened CI, cargo-deny and CodeQL.
- An OSPS Baseline target.

**Re-assessment triggers:** a legal home (a foundation, a university or a spin-off), monetisation, or commercial distribution by the project. Any of these leads to an ADR informed by legal advice.

## Change history

| Date | Change | Decided by |
|---|---|---|
| 2026-12-26 | `PSF-2.0` allowed for the npm package argparse only, as a development-only dependency, never for anything that ships. argparse changed its licence from `Python-2.0` to `PSF-2.0` in version 3, which Stylelint 18 needs through js-yaml 5. Asked "May stylelint 18 use argparse, licensed PSF-2.0, in development tools only?", the owner answered "Allow for dev tools" ([OD-36](../planning/open-decisions.md)). `ci / licenses-npm` enforces both limits | Owner decision, 2026-12-26, relayed by the coordinator |
| 2026-11-26 | `BlueOak-1.0.0` and `Python-2.0` allowed for development-only dependencies, never for anything that ships in the app, the CLI, the wheel or the WASM build. `0BSD` and `MIT-0` allowed everywhere, and added to `deny.toml` so the Rust and npm checks agree. `CC-BY-4.0` confirmed as covered by the data-licence rule for development-only npm dependencies. The npm licence check now exists (`ci / licenses-npm`) and enforces these scopes. Current users are listed in [Allowed](#allowed) | Owner decision, 2026-11-26 |
