# 2026-12-28: Sending the notes to other programs (C04-T09b)

> **Date(s):** 2026-12-28. **Phase:** C04. **Author:** Lane U session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0017 "Live output"](../../decisions/0017-ipc-protocol-v1.md#live-output), [ADR-0012](../../decisions/0012-privacy-and-telemetry.md), [keyboard §5.20](../../design/keyboard-and-navigation.md#520-sending-to-other-programs-c04-t09b), [C04-T09a](2026-12-28-c04-t09a-music-settings.md)

## Context and phase

The command line has sent MIDI and OSC since C04-T06. In the desktop app nothing could. The design and the wording of the protocol were approved by the coordinator on 2026-12-28.

## What was done

- **`sonarithm-axonote-live`:** an address described before anything is opened, OSC without MIDI's limit, a MIDI port opened only if it is still the one that was listed, and no failure while nobody listens yet.
- **App core:** four commands and an event. A port or a socket opens in one place, with a token that works once.
- **Desktop app:** the dialog "Send to other programs…", the line in the Status region, "Stop sending".
- **Beside it:** the preview of an instrument (T09a) lasted longer than the 1 s of HS-04. It now has three notes of 0.2 s at four a second, with a test named after the rule. The Profiles dialog takes its instruments from the app core.

## Decisions

- **The consent is for the data.** Other data ends what goes over the network, before a note of it goes out. MIDI and loopback stay, except for another project.
- **Live streams are not sent.** Each window is a new Score, and starting over with it would cut the notes that sound. That is C04-T12.
- **Sonification off does not end it,** so that somebody can listen in the other program alone. So the Status region shows it at all times.

## What was learned

- Linux reports a UDP packet that found nobody with the next one (`ConnectionRefused`, every second packet in a trial on loopback). Windows reported nothing in the same trial.
- Linux refuses to connect a socket to a broadcast address without the option for it, seen with loopback's own. For the broadcast address of a real network on Windows this was not tried.
- The ticks and the reference tone are notes of the Score, so they go out too.

## Checks

On Windows, on the branch that joins the finished work after v0.4.0. Firefox does not start on this computer.

- **Rust:** the live crate, app core and i18n, 565 passed, 4 ignored, none failed. Clippy (with the command line), `cargo doc`, codegen and the dependency rules without a complaint.
- **Whole browser suite, before the Checks tab (C05-T11) joined that branch:** Chromium 644 passed, WebKit 641 passed and 3 skipped, none failed. After it, the files of this task and of the music settings: 10 passed in each.
- **Desktop unit tests:** 346 passed. Types and lint clean.
- **Consent:** a stand-in for the ports and sockets shows that describing, compiling, playing and opening a project open nothing. A real receiver on loopback gets the three notes of the agreed data and nothing of other data; without the check it got the other data's notes too.
- **Broken on purpose, each made a test fail:** the one-time token, the check for other data, addresses that reach many computers, the preview's length, the focus after "Stop sending", the sentence "Nothing plays yet", and the end of the sounding notes in each of its three places. The last was not noticed at first; its test is strict now.
- **Only in CI:** the refusal of a broadcast address (a test for Linux), and the Linux side of "nobody listens yet".
- **Not checked:** a real MIDI device or OSC program, the broadcast address of a real network, the real app, a screen reader, and by ear.

## Next steps

- [ ] The real app with a MIDI device and an OSC program, and a screen reader (HP-22).
- [ ] The three notes of the preview by ear (HP-21).
- [x] MIDI does not carry loudness and position along a glide (F-331): repaired with [C04-T12, part 2](2027-01-01-c04-live-voices.md).
- [ ] C04-T12: live streams.
