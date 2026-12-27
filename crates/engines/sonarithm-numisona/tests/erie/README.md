# Erie gallery subset (import fixtures)

These Erie specs test NUMISONA's Erie importer (A06-T08, C05-T10, 04 §9). Each is modelled on an example of the [Erie editor gallery](https://see-mike-out.github.io/erie-editor) and uses the constructs that example shows. They were written for SONARITHM from Erie's published [documentation](https://see-mike-out.github.io/erie-documentation); no Erie source code or gallery file was copied. The data is synthetic.

| Fixture | Gallery example | Constructs |
|---|---|---|
| `time-series.json` | Time Series | continued tone, absolute time with `length`, pitch range as note names, `scale.title` |
| `histogram.json` | Histogram | `bin` and `aggregate` transforms, relative time with `band`, `scale.zero`, `config`, a file URL |
| `sparsity-simple.json` | Sparsity (simple) | `tapCount`, nominal time, `speechBefore` |
| `sparsity-and-length.json` | Sparsity and Length | `tapSpeed`, `duration` |
| `interval.json` | Interval | `time2`, explicit domain and range, constant `loudness` |
| `model-fit-overlay.json` | Model fit | `overlay` of a discrete and a continued stream over one dataset, constant `pan` |
| `residuals-sequence.json` | Regression Residuals (bad, good) | `sequence` with named `datasets` |
| `frequency.json` | Frequency | `repeat`, `roundToNote`, a reversed range with negative polarity, JavaScript expressions, `fold`, tone filters, 3D pan, `config` |
| `sparsity-density.json` | Sparsity as density | `aggregate` inside channels, `tapSpeed` with a `band` of 2 s |
| `confidence-envelope.json` | Confidence Envelope (regression) | `fold` read by a `repeat` in overlay, `scale.order` |
| `kernel-density.json` | Kernel Density | `density`, which is not imported, and a `repeat` in sequence |
| `audio-sampling.json` | Audio Sampling | `sampling`, times in beats, a named tick, a time domain |
| `light-spectrum.json` | Exoplanet WASP-96b | `time2` with intervals of different lengths, `log` and `sqrt` scales |
| `two-repeats.json` | none (the documentation's "Repeat" and "Aggregate" pages) | `repeat` over two fields, `stdevp`, a sorted repeat |
| `binned-time.json` | none (the documentation's "Encoding" page) | `bin` and `aggregate` inside channels |

The last seven came with C05-T10. The gallery examples were chosen by their names; what each fixture contains is SONARITHM's own, from the constructs the documentation describes. Not covered: "Super Mario Opening" and the four linked pages (Audio Narrative, Chart Reader, War Casualties, Covid-19 Death Adds Up).
