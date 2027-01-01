# Golden files

Checked-in expectations that more than one test suite reads.

| Directory | What | Checked by | Regenerate |
|---|---|---|---|
| `parity/` | A spec, its CSV, the Score the facade compiles for it (engine versions written as `*`, since they change with every release) and the SHA-256 of its default WAV render | `crates/sonarithm/tests/parity.rs` (Rust facade) and `bindings/python/tests/test_parity.py` (Python package): both front ends must produce this Score, value for value | `UPDATE_PARITY=1 cargo test -p sonarithm --test parity`, with the reason in the PR |
| `audify-slow/`, `benchmark-10s/`, `compensation-sweep/`, `context-cues/`, `earcons/`, `function-cues/`, `glide-sweeps/`, `insight-cues/`, `limiter-stress/`, `low-confidence-timbre/`, `monitoring-soundscape/`, `soundfont-glide/`, `stereo-placement/`, `taps-and-short-notes/`, `instrument-*/` (six) | Golden-audio cases of the render engine: a `case.json` manifest (hashes and metrics, no audio) and, for handcrafted Scores, a `score.json` | `cargo xtask golden` and the `golden` and `golden-compare` CI jobs (A05-T11, below) | `cargo xtask golden --update --reason "<why>"`, in its own PR |

## Golden-audio cases (A05-T11)

Each directory is one case: `case.json` (the manifest) and, for handcrafted Scores, `score.json` (Score IR). The policy is in [testing-strategy §5](../../docs/engineering/testing-strategy.md#5-golden-audio-tests). The harness is `cargo xtask golden` (`xtask/src/golden.rs`).

**Storage (OD-08, decided in A05):** no reference audio is committed. A05 renders are bit-identical across Windows, Linux and macOS (F-039), so each manifest records the reference render's SHA-256 and its metrics: length, integrated loudness, true peak, sample peak, RMS and the spectral centroid of each second. CI renders every case on all three OSes, checks each against its manifest and at block sizes 64 and 1024, and compares the Windows and macOS renders with the Linux ones (PB-06). The renders stay downloadable as workflow artifacts (`golden-<os>`, 14 days) for listening.

| Case | What it covers |
|---|---|
| `audify-slow` | Audification of slow data (C03-T05, RFC-0007 amendment 4, F-258): 20 weeks of hourly values from a formula, audified with no k. The speed-up of 28,800,000 was refused before the amendment. The only case with an audification, so it also covers the resampler (ADR-0030) and the audifier voice. The 3-hour cycle sounds at 2,667 Hz; a wrong interpolation adds an image at 5,333 Hz and moves the centroid. `crates/sonarithm/tests/audify_slow.rs` holds the formula and checks that `score.json` matches a fresh compile; the file has a day of samples to a line |
| `benchmark-10s` | The DS-006 benchmark Score, 10 s: mallet and square data tracks, sine ticks, triangle monitoring |
| `compensation-sweep` | ISO 226:2023 compensation (SDR-24) over the expanded SDR-08 range |
| `earcons` | Every compiled earcon kind, with seeded noise (the B03-T06 set) |
| `function-cues` | Function cues (C03-T04, RFC-0007 §2, A11Y-28): a function from a formula, played as a mallet glide with every earcon a function can have, three of them standing for several features within 150 ms. The sounds, the 150 ms and the priorities are proposals until the listening check (HP-21). `crates/sonarithm/tests/function_cues.rs` checks the kind and time of each cue, that `score.json` matches a fresh compile, and that each cue is heard at its time without the glide: a missing `E-ZERO` or a cue 0.1 s off can stay within the tolerances of this harness |
| `glide-sweeps` | Glides with moving pitch, level, pan and brightness |
| `insight-cues` | ECHOMETRIC's insight cues (C05-T04, RFC-0009 §3): two mallet series with an `E-LANDMARK` on each turn, up to four a second, and one where a turn and the outlier share a row. One earcon for every insight type and the 150 ms merge window are proposals until the listening check (HP-21): listen for whether the cues hide the notes. `crates/engines/sonarithm-echometric/tests/insights.rs` checks that `score.json` matches a fresh compile |
| `limiter-stress` | The master true-peak limiter on a +12 dB chord |
| `low-confidence-timbre` | The experimental low-confidence timbre (C02-T09b, SDR-43, RFC-0006): exact, then estimated values at confidence 1.0 and 0.3, compiled with `experimental.lowConfidenceTimbre` on. Expected per-second centroids: about 1518 Hz (exact), 1263 Hz (confidence 1.0: SDR-43's fixed step for the estimate class), 1145 Hz (0.3) and 1483 Hz (exact), at the same pitches every second. `crates/engines/sonarithm-numisona/tests/experimental.rs` checks that `score.json` matches a fresh compile; the Score with the switch off is checked to be byte-identical to one without the block |
| `monitoring-soundscape` | The monitoring soundscape (B06-T04, SDR-35): the bed brightening on three events of rising salience, `E-STREAM` and a configured `E-ALARM`. `crates/engines/sonarithm-sonotrace/src/monitor/tests.rs` checks that `score.json` is the module's output |
| `context-cues` | Tick clicks (SDR-16) and the dynamic reference tone (SDR-17) over a rising and falling mallet series, compiled with NUMISONA and AUDAXIS (B03-T05). `crates/engines/sonarithm-audaxis/tests/context.rs` checks that `score.json` matches a fresh compile |
| `stereo-placement` | x on pan from left to right and y on pitch, compiled with NUMISONA and AUDAXIS (B03-T11, SDR-30). `crates/engines/sonarithm-audaxis/tests/spatial.rs` checks that `score.json` matches a fresh compile |
| `taps-and-short-notes` | Tap counts 1–8 (A11Y-13) and notes from 2 ms to 40 ms (SDR-22) |
| `instrument-mallet`, `instrument-sine`, `instrument-square`, `instrument-clarinet-like`, `instrument-soft-pad` | The instrument library (C04-T03, FR-071, SDR-29): one phrase per preset, with a note at the SDR-22 ramp floor, two brightness values and a held note. The clarinet-like and soft-pad sounds are proposals until the listening check (HP-21) |
| `instrument-soundfont-fixture` | SoundFont playback (C04-T04): a looped-sine SoundFont written by the case (`sineSoundfont`, nothing committed), with a note 37 cents off a key (continuous pitch through pitch bend, SDR-10) and a chord. SoundFont audio is platform-dependent in its low bits (ADR-0013 amendment 2026-12-07), so other platforms compare it within the tolerances only |
| `soundfont-glide` | SoundFont glides (C04-T11, SDR-10) on the same made sine: one inside ±2 semitones, one over two octaves that widens the bend range, one with moving gain and pan, and a plain note after them. A new onset in the wide glide moves the hash, but may stay within the tolerances: `crates/sonarithm/tests/soundfont_glides.rs` measures the pitch against the curve, and `crates/engines/sonarithm-axonote/tests/soundfont.rs` checks that there is no onset. Compared within the tolerances on other platforms, as above. Not listened to yet (HP-21) |

### Commands

```bash
cargo xtask golden
```

Checks every case. It fails when a render's length changes, when its loudness or centroid moves beyond the case's tolerances, or when another block size gives different audio. A changed hash within tolerance is reported, not failed.

This is a debug build, in which the SoundFont cases can have another hash, far inside the tolerances (F-335). The references are release renders, as CI makes them, so to compare hashes, and to write the reference of a SoundFont case, use `cargo run --release -p xtask -- golden`.

```bash
cargo xtask golden --update --reason "why the output changed"
```

Rewrites the references, optionally only for named cases, and prints each case's change. Put the reason and the printed deltas in the PR, keep golden updates in their own PR, and listen to every changed case (headphones, low level) before approving (testing-strategy §5.3).
