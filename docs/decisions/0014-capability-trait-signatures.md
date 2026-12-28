---
status: accepted
date: 2026-10-19
decision-makers: ["@DuhItzAniket"]
consulted: ["coordinator agent (Claude Code), under the owner's delegation of ADR approvals"]
informed: []
---

# 0014 · Capability traits are generic over the data type and take spec fragments

## Context and problem statement

[05 §3](../architecture/05-compiler-and-score-ir.md#3-engine-registry-and-capability-traits) sketches the capability traits in `sonarithm-core` with parameters such as `&TrackSpec` (a `sonarithm-spec` type) and `DataBundle`, `DataView` (`sonarithm-data` types, A04). But `sonarithm-core` depends on no other SONARITHM crate ([02 §3](../architecture/02-repository-and-crate-layout.md#3-dependency-rules-enforced) rule 1), and the only crates that see both spec and data are the engines and the compiler. The traits must live in core, because engines implement them and the compiler calls them, yet core cannot name those types. A03-T04 has to finalize the signatures without designing the data layer, which belongs to A04.

## Decision drivers

* 02 §3 rule 1 (core is self-contained) and rule 2 (engines communicate only through core types).
* Do not pre-empt A04's `DataBundle` design or change the spec contract (RFC-0001).
* Plugins (ADR-0009) will cross a WIT boundary, where spec input arrives as JSON.
* Determinism and testability: tests must be able to build a registry with fake engines.

## Considered options

* **A. Generic traits plus spec fragments:** `Source<D>`, `Analyzer<D>`, `Encoder<D>`, `ContextProvider<D>`, `Engine<D>` and `Registry<D>` are generic over the compiler's data type `D`; spec input is a `SpecFragment` (compact JSON plus its JSON pointer) that engines parse into `sonarithm-spec` types.
* **B. Move `DataBundle` and the spec types into core:** core would depend on `arrow-array` and `schemars` and own the spec language.
* **C. A data-access trait object in core:** a `DataView` trait with column accessors that `sonarithm-data` implements.

## Decision outcome

Chosen option: **A**, because it keeps every dependency rule, commits to nothing about the data layer before A04, and matches the plugin boundary. The compiler fixes `D` (its own data type in the A03 skeleton, `sonarithm_data::DataBundle` from A04). `Shaper` works on the `Score` only and is not generic. `Sink` and `VoiceProvider` from the 05 sketch are added with their first implementations (A05, C04), and the navigation tree joins `ContextProvider` in B03; these are additive.

### Consequences

* Good: core stays small, Arrow-free and wasm-friendly; A04 designs `DataBundle` freely.
* Good: native engines and Stage D plugins receive the same JSON fragments.
* Good: `Registry<()>` with fake engines makes registry tests trivial.
* Bad: engines parse their fragment again (cheap: fragments are small, and the spec is already validated).
* Bad: generic traits mean `dyn Encoder<D>` objects are tied to one `D`; a second data type would need a second registry. None is planned.

**Acceptance (2026-10-19).** Accepted by the coordinator agent under the owner's standing delegation of ADR and spec approvals. The owner reviews it with the morning report. Rationale: option A keeps every dependency rule in 02 §3 and doesn't pre-empt A04's data design; A04 has since built `DataBundle` independently. Native engines and Stage D plugins also receive the same JSON spec fragments.

### Confirmation

A03-T04 tests register fake engines in a `Registry<()>`; A03-T09 compiles a spec end to end through the generic registry; A04 instantiates it with `DataBundle`. Revisit if A04 finds that analyzers and encoders need a data view that cannot be expressed through `D`.

## Pros and cons of the options

### A. Generic traits plus spec fragments

* Good, because no crate boundary moves.
* Neutral, because each engine deserializes its fragment.
* Bad, because trait objects are per data type.

### B. Move `DataBundle` and the spec types into core

* Good, because the 05 sketch would compile as written.
* Bad, because core would carry Arrow arrays and the whole spec language, and the spec crate would shrink to validation, contradicting 02 §2.

### C. A data-access trait object in core

* Good, because engines would be decoupled from Arrow.
* Bad, because it designs data access in A03, before A04 has measured what transforms and encoders need, and adds dynamic dispatch on hot paths.

## More information

Implemented in `sonarithm_core::engine` (A03-T04); 05 §3 links here. Related: [ADR-0007](0007-engines-as-pipeline-capabilities.md), [ADR-0009](0009-wasm-plugins-compile-time.md), [RFC-0001](../rfcs/0001-spec-v0.1.md) (spec v0.1, accepted 2026-10-19; [ADR-0015](0015-spec-v0.1-frozen.md)).

## Amendments

| Date | Change | Approved |
|---|---|---|
| 2026-11-26 | Lint is a core `Linter` pass over the finished compile, not a `Shaper`; it writes nothing to the Score ([ADR-0032](0032-the-lint-pass.md)). `ShaperStage::Lint` stays in the IR, unused | Coordinator, under the owner's delegation (C05 phase plan, D2) |
| 2026-11-26 | `Analyzer::analyze` takes an `AnalysisRequest` (the `analysis` fragment and, per data track, its field and the rows it plays in play order) instead of the bare fragment, and `Annotation` gains `field`, `track` and `params` ([RFC-0009](../rfcs/0009-echometric-insights-in-the-score.md) §1). `CompilerData` gains `play_rows` | Coordinator, under the owner's delegation (RFC-0009 acceptance; the per-track form after #506's review) |
| 2026-12-07 | `VoiceProvider` arrives with its first implementation, AXONOTE's SoundFont voices (C04-T04). Core gains traits only, with no dependency: `VoiceProvider` (`check` and `check_track` at compile time with no I/O, `is_builtin`, and `prepare` from bytes the host read), `PreparedInstrument` (makes a track's voices off the audio thread) and `InstrumentVoices` (the real-time half: slot-based `note_on`, `set_frequency`, `note_off`, `render`, `reset`, all allocation-free). `Registrar::voice_provider(kind, …)` registers one per `instruments` kind (`SNR-COMP-017` on a duplicate). The compiler checks each `instruments` entry with its provider (`SNR-COMP-038` when none plays the kind, `SNR-COMP-035` when a name hides a built-in preset) and returns them in `Compiled::instruments`; the Score IR is unchanged. The render engine resolves a track's instrument from the host's prepared table first, then its presets, then the mallet | Coordinator, under the owner's delegation (C04-T04 design review, 2026-12-07) |
| 2026-12-10 | Where the host reads a prepared instrument's file (C04-T04 app transport): `prepare_instruments_in(&compiled, base)` takes the folder relative paths are read from (`prepare_instruments` passes the spec's own). An absolute path is read as written; a relative path with no folder is never read from the working directory, but listed as `unresolved`, and its tracks play the mallet. `RenderOptions::instrument_dir` gives export the same folder | Coordinator, under the owner's delegation (2026-12-10) |
| 2026-12-26 | Amends the row above: a render never plays another instrument unless the caller chose that. When a relative instrument path has no folder (a spec built from text or a dict), every render that makes sound (`render_to_file`, its stems, `render_wav`, and the CLI and Python calls on them) fails with `SNR-RENDER-002`, naming the instrument and its relative path as written, and writes nothing. The caller gives a folder with `Spec::with_base_dir` (`base_dir` in Python) or `RenderOptions::instrument_dir`. `prepare_instruments` still lists `unresolved`, and a compile alone succeeds. The desktop app's live playback keeps the mallet with `SNR-APP-099`, because there the user is told. There is no option to accept the mallet: the manifest would have to record it, which needs a new manifest version | Coordinator, under the owner's delegation (2026-12-26) |
| 2026-12-26 | The same rule covers names: a render refuses an instrument name that is neither a built-in preset nor defined in `instruments` (`SNR-RENDER-001` as an error, with the closest names), and writes nothing. `sonarithm_render::unknown_instruments` is the one check; the exporter (so also `cargo xtask replication`), the facade, the CLI's `play` and `study`, and Python use it. The desktop app's live playback keeps the mallet and says so. A plan still falls back to the mallet, for live playback. The Erie importer writes `mallet` for an instrument SONARITHM lacks and reports it as unmapped (`SNR-ENG-080`), because a name passed through could no longer render | Coordinator, under the owner's delegation (2026-12-26) |
| 2026-12-26 | The same rule covers glides: a SoundFont cannot play them yet, so every render in the facade (`render_to_file`, its stems, `render_wav`, and the CLI, Python and desktop export on them) refuses a SoundFont track that has any, with `SNR-ENG-523` as an error that names the track, and writes nothing. The compile still only warns, and live playback (the desktop app and the CLI's `play`) plays them with the mallet and warns. The check is in the facade, not the exporter, because the code is AXONOTE's and the exporter knows no engine. Real SoundFont glides are the proper fix (C04-T11) | Coordinator, under the owner's delegation (2026-12-26) |
| 2026-12-28 | Replaces the amendment on glides of 2026-12-26 (C04-T11): a SoundFont track plays its glides itself, live and in a file, so `SNR-ENG-523` is retired and no render refuses them. `InstrumentVoices` gains `set_level(slot, gain, pan)`, required, because a glide moves gain and pan as well as pitch; `set_frequency` keeps its signature. A glide is one held note whose pitch bend range widens with the glide, as far as the region check allows (F-284), at most ±48 semitones; past that the note starts again at the nearest key. The 48 semitones are an engineering limit, not a research value. A glide is resumed part-way through after a seek, a loop or a pause; a note still is not. `PreparedInstrument` gains `holds()`, `true` by default; a host warns with `SNR-ENG-525` when a track with glides plays an instrument that fades out by itself. A render reports it in its diagnostics. The Score IR is unchanged | Coordinator, under the owner's delegation (C04-T11 proposal, 2026-12-28) |
