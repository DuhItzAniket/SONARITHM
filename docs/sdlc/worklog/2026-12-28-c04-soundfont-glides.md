# 2026-12-28: SoundFont glides (C04-T11)

> **Date(s):** 2026-12-28. **Phase:** C04. **Author:** AXONOTE session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0014](../../decisions/0014-capability-trait-signatures.md), [07 AXONOTE](../../architecture/07-engines.md), [how-to](../../how-to/soundfonts.md), F-284, F-331, F-333

## Context and phase

- A SoundFont track refused its glides in a file and played the mallet live. Branch `c04-t11-soundfont-glides`, from `batch/next` at becfb2c1. It stays apart until v0.4.0 is out.

## What was done

- The voices: a glide is one held note. Its bend range widens with it, up to a limit computed for each preset from its shortest loop, at most ±48 semitones. `InstrumentVoices` gains `set_level`.
- The render graph moves external glides every 32 frames, and resumes them after a seek, a loop or a pause.
- `SNR-ENG-523` retired. `SNR-ENG-525` new: a glide on a SoundFont that fades out by itself can fall silent.
- Who makes the sound learns of it: the CLI's `render` and `play`, Python (a `UserWarning`; `render` returned only the manifest and lost such warnings before), and the desktop app when it compiles and in the export dialog (`ExportResult.diagnostics`, additive, ADR-0017).
- The fuzz target glides over the whole keyboard on every file it loads, at the lowest output rate, with a seed whose loop is only just long enough for notes.
- A how-to for SoundFonts. There was none.

## Decisions

| Decision | Why | Record |
|---|---|---|
| Widen the bend range, and do not start the note again every 2 semitones | an onset that the data does not have could be taken for an event | ADR-0014 |
| ±48 semitones | an engineering limit, not a research value | ADR-0014 |
| A preset holds when every key has one region that loops and sustains | "every region" would warn about an instrument with a short attack noise over a held sound | 07 |
| The export says `SNR-ENG-525` although the compile said it | the compile may be long ago, and who exports is who hands the file on. The compile's own diagnostics are not repeated | ADR-0017 |
| No warning in the render manifest | it holds no warnings today; see the proposal below | this entry |

## Measurements

The pitch against the curve, measured in the rendered audio of a generated sine SoundFont: at most 1.05 cents away, and in all eight glides within the bound that follows from rustysynth's 64-frame block and half a bend step. The table and what it does not show are in F-333.

## Checks

On Windows, on this branch:

- **Tests of the eight Rust crates that changed or use the change:** pass, with the allocation check while glides move, change speed and end. Clippy and rustdoc have no warnings.
- **Golden cases:** the 19 older ones are identical. `soundfont-glide` is new. All replication files match.
- **Fuzz target `sf2_prepare`:** the 307 files of the corpus and 180 seconds of new input, about 279,000 runs, without a crash.
- **WebAssembly:** `cargo xtask wasm-check` passes.
- **Python:** the wheel built and installed, 29 tests pass.
- **Desktop:** types, lint and the Node tests of `apps/desktop`, `packages/i18n` and `packages/ipc` pass. The export dialog's 10 browser tests pass in Chromium and in WebKit. The desktop host crate compiles; its own tests were not run.

- **Not tested:** real instruments, by ear or by measurement (HP-21); the desktop app with a real SoundFont; macOS and Linux.

## Proposal for after v0.4.0: warnings in the render manifest

Not decided. The coordinator takes it up after v0.4.0 as a task of its own.

> Version 6 adds `warnings`: what the render warned about, each with its `code` and `message`, in the order reported. Left out when there is none, so every other manifest keeps its version, its bytes and its hash.

- It would hold every warning of a render, not only `SNR-ENG-525`. So the manifests of renders that warn today change too. The golden and replication manifests have to be looked at first.
- Messages name tracks and instruments, never a path.
- The schema is generated. Versions 1 to 5 still read.
- What it is for: the file outlives the terminal it was made in. Whoever gets the file and its manifest later cannot see today that a part of the data may be silent.

## Next steps

- The coordinator merges the branch after v0.4.0. Its changelog entry then belongs under the version after it.
- F-331: live MIDI output does not send the loudness and pan along a glide.
