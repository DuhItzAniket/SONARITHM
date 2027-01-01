# 2027-01-01: Live output keeps what sounds (C04-T12, parts 1 and 2)

> **Date(s):** 2026-12-28 to 2027-01-01. **Phase:** C04. **Author:** AXONOTE session, written by an AI agent, not yet reviewed.
> **Related:** [07 AXONOTE](../../architecture/07-engines.md), [C04-T09b](2026-12-28-c04-t09b-live-output.md), F-331, F-334, F-335

## Context and phase

- C04-T12 sends a live stream over MIDI and OSC. Its design has four parts; the coordinator approved it on 2026-12-28 and asked for the first two before C04-T09b ships, because that brings F-334 into the desktop app.

## What was done

- **Part 1:** `MidiVoices` and `OscVoices` walk through a Score and remember which note has which channel or slot. The schedules are the same walk at once.
- **Part 2:** `LivePlayer` keeps them. After Play or a seek, a glide is started again at its last point. Channel volume and pan follow a glide. `SNR-ENG-540` comes when a note is released early, not in advance.
- **Beside it (F-335):** `soundfont-glide` had another hash on the join. The check was a debug build and the reference is a release render. The reference stays. `cargo xtask golden` says so now, and refuses to write the reference of a SoundFont case from a debug build.

## Checks

On Windows:

- **No message changed in part 1:** the two snapshots, and a throwaway test of 4,000 random Scores against the encoder before, message by message, MIDI and OSC.
- **Part 2 on the code before:** the three new tests fail there. After Play the pitch bend stood at 50 cents and no note sounded.
- **Tests:** both AXONOTE crates 92, the app core's output tests 22, the command line 44, all passed.
- **Not checked:** a real synthesizer, a real MIDI port, and by ear (HP-20, HP-21).

## Next steps

- [ ] Part 3: `go_on`, which takes the next window of a stream.
- [ ] Part 4: the app core, with Lane U.
