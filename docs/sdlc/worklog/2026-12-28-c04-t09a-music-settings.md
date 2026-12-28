# 2026-12-28: Musical settings in the Inspector (C04-T09a)

> **Date(s):** 2026-12-28. **Phase:** C04. **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0017 "Musical settings"](../../decisions/0017-ipc-protocol-v1.md#musical-settings), [keyboard §5.8](../../design/keyboard-and-navigation.md#58-inspector), SDR-10, SDR-29

## Context and phase

AXONOTE has had scales since C04-T02 and its instrument library since C04-T03, and nothing in the app could choose either. The design was approved by the coordinator on 2026-12-28, in two parts; this is the first. The branch stands on the profiles (B05-T10) and joins after v0.4.0.

## What was done

- **AXONOTE:** `Scale::cost_within`, what a scale costs in a pitch range.
- **App core:** `music_scales`, `instrument_preview`, and the instruments in `spec_effective`. The preview is a compiled spec of three values with an output of its own, so a SoundFont sounds as itself, and the loaded Score keeps its place.
- **Desktop app:** the section "Music, AXONOTE" in the Inspector.

## Decisions

- **The cost counts the ends of the range.** The design's table took half of the widest step. A pitch never leaves its range, so at an end it can move further: with C major pentatonic between 400 and 1,400 Hz up to 165 cents instead of 150, and two values can sound the same within 15 percent of the range instead of 14.
- **One command for all scales** instead of one call for each, since every option in the list says how many pitches it leaves.
- **A scale's name is written alone,** so a tuning of the spec's own stays when another scale is chosen.

## Checks

On Windows, on the branch that joins the finished work after v0.4.0. Firefox does not start on this computer.

- **Rust:** AXONOTE, app core, i18n and facade, 743 passed, 4 ignored, none failed. After moving onto newer commits of that branch the first three again, 620 passed, and after the last change the app core, 511 passed. Clippy, `cargo doc`, codegen and the dependency rules without a complaint.
- **Browser:** the files of the music settings, the Inspector, the mode and the profiles, 29 passed in Chromium and 29 in WebKit.
- **Desktop unit tests:** 337 passed. Types and lint clean.
- **Broken on purpose, each made a test fail:** the focus after the change to Presentation mode, the cost at the ends of the range, speech after a preview was stopped, and the guard for live streams.
- **Not checked:** the whole browser suite with this change, the real app, a screen reader, and by ear.

## Next steps

- [x] T09b: MIDI and OSC, with the question before any socket ([worklog](2026-12-28-c04-t09b-live-output.md)).
- [ ] The listening check (HP-21): the three notes of the preview are a proposal.
- [ ] A screen reader (HP-22) and the real app.
- [x] The list of instruments in the Profiles dialog was still written into the UI (T09b).
