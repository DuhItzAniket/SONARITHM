# 2026-12-26: C04 AXONOTE, a render never replaces an instrument

> **Date(s):** 2026-12-26. **Phase:** C04. **Author:** AXONOTE lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md)

## Context and phase

- Phase: C04 — [roadmap entry](../../planning/roadmap.md)
- Starting point: C04 merged onto `local/next`. Checking the merge showed that a Python dict spec with a relative SoundFont path rendered with the mallet and said nothing ([F-285](../../research-paper/findings-log.md)).

## What was done

- Every render in the facade refuses an instrument it could not read (`SNR-RENDER-002`), and writes nothing. The error names the instrument and its relative path as the spec writes it; a path that starts at a root, a drive or a home folder is named by its file alone.
- Python's `Spec.from_dict` and `Spec.from_json` take `base_dir`. In Rust, `Spec::with_base_dir` already existed.
- A notebook shows the reason in place of the player, with the description as before.
- An export from an unsaved desktop session asks the user to save first. Live playback keeps the mallet with `SNR-APP-099`.

## Decisions

| Decision | Why | Record |
|---|---|---|
| A render never plays another instrument unless the caller chose that | A file has no listener to warn | [ADR-0014](../../decisions/0014-capability-trait-signatures.md) amendment 2026-12-26 |
| No option to accept the mallet | The manifest would have to record it, which needs a new manifest version | The same amendment |

## Next steps

- C04-T08, the OSC half: drafted the same day in [the live OSC guide](../../how-to/live-osc.md), from the source and each program's documentation. Nobody has followed a recipe yet, so the task is not done. The MIDI-file recipes wait for C04-T05 (OD-21).
- Found while writing it: `note` puts the slot first, so a receiver that reads one value per address gets the slot, not the pitch. Per-parameter addresses would fix that, but change the OSC interface: the coordinator's decision.
- Done the same day, on `c04-unknown-preset`: a misspelled preset name, such as `sqaure`, rendered as the mallet. The CLI printed the warning (`SNR-RENDER-001`), but Python dropped it, and so did the app's live playback. Every render now refuses it; live playback says it. The Erie importer passed unknown names through, and one of them was silent (a constant `timbre`); it now writes `mallet` and warns.
- Glides on a SoundFont track still play the mallet in a file (`SNR-ENG-523` warns at compile). Whether the same rule refuses them is the coordinator's decision.
