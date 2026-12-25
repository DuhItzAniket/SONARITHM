# 2026-12-06: C04 AXONOTE, quantize shaper and stem export

> **Date(s):** 2026-12-06. **Phase:** C04. **Author:** AXONOTE lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md)

## Context and phase

- Phase: C04 ([roadmap](../../planning/roadmap.md)), tasks C04-T02 and C04-T07.
- Starting point: only C04-T01 (#363) was done. The work was local only, on branches cut from `local/integration` at 7afb664f.

## Goals

- C04-T02: the `sonarithm-axonote` crate, with the `Quantize` shaper and the analysis guard.
- C04-T07: stem export, one file per bus, with manifest entries.

## What was done

- **C04-T02** (branch `c04-t02-axonote-quantize`):
  - Snapping to RFC-0004 §7 scales: named scales in 12-TET or custom cents, and custom scales. Ties go to the lower degree, and a pitch stays inside its track's range.
  - `SNR-ENG-501` reports the resolution lost, in cents.
  - A three-layer analysis guard (`SNR-SPEC-040`, the compiler's skip, `SNR-ENG-500`).
  - The facade registers AXONOTE only when a spec has `music.quantize`.
  - Tests: unit tests, a Score snapshot, property tests, and the `sdr_10` property over generated specs.
- **C04-T07** (branch `c04-t07-stems`, on top of T02):
  - `TruePeakLimiter::process_tapped`, `GraphConfig::stem` and `OfflineRender::stem`.
  - `ExportOptions::with_stems`, `RenderOptions::with_stems` and CLI `--stems`.
  - Render manifest v4 adds `stems`. A manifest records the lowest version that can read it, so exports without stems still write v3.
  - Each stem takes the master's gains, so the stems sum to the master (F-282).

## Decisions

| Decision | Why | Record |
|---|---|---|
| AXONOTE is built per spec (`Axonote::for_spec`) and registered only when `music.quantize` is present | A shaper does not see the spec, and registering AXONOTE everywhere would change unrelated Score hashes | F-280; coordinator approval |
| `just` tuning stays reserved | RFC-0004 Q13 asks for a cited 5-limit table, and none was found | F-281 |
| Stems share the master's bus, limiter and normalization gains | Only this gives an exact sum. A stem played alone can sound "pumped" | F-282; ADR-0013 amendment 2026-12-06 |
| A manifest writes the lowest version that can read it | 91 replication records and existing manifest hashes do not move | ADR-0013 amendment 2026-12-06 |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| The `SNR-ENG-503` test failed | Validation refuses an unknown scale in every spec version, not only 0.2 | `SNR-ENG-503` is documented as a backstop; the test now asserts `SNR-SPEC-043` |
| The invariant property failed on shift size | A range edge moves a pitch to the degree on its other side, up to a whole step | The bound and the `SNR-ENG-501` text now say so |
| A "quiet" stem fixture engaged the limiter | Overlapping mallet notes at 0 dB track gain | The fixture uses −18 dB; the sum held in both cases |
| `cargo deny` advisories failed | calamine RUSTSEC-2026-0628 and a yanked pin-project-lite. Both predate this work and are outside C04 | Reported to the coordinator; not fixed here |

## Measurements

| What | Value | Conditions | Logged in |
|---|---|---|---|
| Golden audio with stems off | All cases identical, at blocks 64, 256 and 1024 | `cargo xtask golden`, Windows | here |
| Replication | 91 specs; all 129 generated files match | `cargo xtask replication`, Windows | here |
| Stem sum residual | < 1e-6 in float with the limiter engaged; < −90 dBFS in 24-bit | the tests in `stems.rs` and `offline.rs` | F-282 |

## C04-T03 (branch `c04-t03-instruments`)

- The render engine's `Instrument` gains `clarinet-like` and `soft-pad`, both sound-design proposals (INFER) until HP-21. AXONOTE gets the `instruments` catalogue, and the mallet stays the default (SDR-29).
- Not a spec change. A track's `instrument` is a free string in the spec (`TrackSpec::instrument: Option<String>`), and the schema lists no preset names, so the new names need no codegen and no RFC. The render engine resolves names, and its `SNR-RENDER-001` help text lists the presets.
- Five golden cases, `instrument-*`, are added; their first references are written on a builder slot. No existing reference may move.
- `VoiceProvider` is deferred to C04-T04 (ADR-0014). No SoundFont is bundled (OD-22).

## Owner steps

- [ ] HP-21: listening check of AXONOTE's presets (owner or co-design partners). Covers the clarinet-like and soft-pad sounds (golden cases `instrument-clarinet-like` and `instrument-soft-pad`) and their filter and ramp proposals in sound-design §3.1. Record the result in the findings log. Not blocking (implementation-plan HP-21).

## C04-T04 (branch `c04-t04-soundfont`) and the state at the pause (2026-12-07)

- **C04-T04:** SoundFont playback through rustysynth. It adds:
  - core voice-provider traits (ADR-0014 amendment);
  - a compiler pass for `instruments`;
  - AXONOTE's `SoundFontProvider`, with MPE-style voices, at most 15 notes per track (`SNR-ENG-520`) and a sine SF2 writer for tests;
  - render resolution of a track's instrument from the host's table first;
  - manifest version 5 listing the instrument files;
  - the facade and CLI host (`prepare_instruments`);
  - golden case `instrument-soundfont-fixture`.
- **Fuzzing (F-284).**
  - An unseeded 2-minute `sf2_prepare` run was clean (3.65 M runs).
  - A seeded run then found a rustysynth out-of-bounds panic in its looping reader, reachable on the audio thread.
  - The fix checks every region before it can play. A maintenance review added more: a sample rate of zero or less is refused, the step stays below 2^20, the check runs under `catch_unwind`, and a `..` path keeps only its file name in the manifest.
  - Verification: a 10-minute seeded run on 656313aa was clean (2.13 M runs). A 10-minute seeded run on af0c3201, with the three regression seeds (negative rate, loop past the data, short loop), was clean (2.81 M runs, peak 438 MB).
- **Green locally (Windows x86_64), each at its tip before the last text-only rebase:**
  - T02: fmt, clippy, nextest, doctests, check-deps, codegen, the wasm32 check and deny.
  - T07: also golden (every case identical), replication (129 files match) and render `no_alloc` with stems.
  - T03: five new golden references; no existing one moved.
  - T04: 366 tests, then 237 after the fixes; deny clean; axonote wasm32 with rustysynth; the seeded fuzz runs above.
- **The last rebase** onto `local/integration` 89891330 was text only (append-only CHANGELOG conflicts), with no build after it.
- **Backup.** The branches are pushed to GitHub as a backup, with no pull request. They go up as their own PR after integration.
- **Waiting:**
  - the Python `stems=` follow-up (`c04-t07b-python-stems`, unbuilt);
  - C04-T06, whose design is settled in the session notes (`c04-t06-live-midi-osc-design.md` §6);
  - HP-21, the listening check (owner);
  - an upstream rustysynth report (owner's decision);
  - the desktop transport hosting SoundFonts (Lane U hand-over note).

## Next steps

- The Integrator fast-forwards both branches into `local/integration` after checkpoint A.
- Python `stems=` keyword (follow-up list).
- C04-T06 next week, from the settled design. The C04-T09 UI and C04-T05 wait on OD-21 or Gate U.
