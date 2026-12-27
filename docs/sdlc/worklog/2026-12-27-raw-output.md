# 2026-12-27: RAW output on Windows (A05-T13)

> **Date(s):** 2026-12-27. **Phase:** A05, B01. **Author:** AXONOTE session, written by an AI agent, not yet reviewed.
> **Related:** [ADR-0016](../../decisions/0016-windows-low-latency-backend.md), [06 §6](../../architecture/06-audio-engine.md#6-backends), [F-032](../../research-paper/findings-log.md)

## Context and phase

- B05 measured that Windows made the app's higher notes about 12 dB louder than they were sent. ADR-0016 had made RAW mode the default on Windows, but the app opened cpal. Branch `raw-output`.

## What was done

- `SystemBackend`: RAW, then normal mode, then cpal, on the same device and always shared. The app and the CLI's `play` and `devices` use it.
- `WasapiBackend` repaired, so that it can be the default: which changes of the default device count, a device that is gone without a word, a refusal of RAW at any step, a chosen device that is off, the buffer setting.
- The player keeps a chosen device that is still there, keeps the position in time over devices with other rates, and names the device that plays now. The app had used the old device's latency after a change.
- The player also keeps the loop in time, and a jump that the engine had not made yet. `sonarithm play` follows a new device's rate, and ends when the device changes and nobody can resume it.
- `TransportState.output`, for a diagnosis.
- The exclusive-mode test runs only with an environment variable that the owner sets: it can silence a screen reader.

## Decisions

| Decision | Why | Record |
|---|---|---|
| Another output only before anything sounds, or in a paused stream | it can be about 12 dB louder | 06 §6 |
| 2 s for an early loss, and one loss forgiven after a later one | a driver that refuses late, against a user who changes settings in Windows | 06 §6 (INFER) |
| The step is not logged | there is no log yet, and a library for it is a new dependency | 06 §6 |
| `study` stays on cpal | it changes the conditions of a study | OD-39 |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| The first version passed its tests and gave a chosen headset's sound to the speakers when RAW died on it | the player always rebuilt on the default device, and the test had chosen the default | a review by other agents; the test now chooses another device. A second review found the loop, the jump and the endless reopening with one output |
| Tests passed with whole parts of the code taken out | they used stand-ins that never failed there | 37 single lines were broken on purpose; the tests notice all but one, which needs a real device, and two that proved to be unnecessary are gone |

## Checks

- On Windows, on the real output and silent: RAW, normal mode and `SystemBackend` open; RAW gave 301 callbacks in 3 s, none late, no underrun, buffer 1,056 frames.
- In the real app (B05, batch-ab614510, one laptop, −60 dB): at 440, 600, 1500 and 3000 Hz Windows measures exactly the level that the app sent, where the build before was 8.7 to 12.1 dB louder (F-032).
- In the real app on ff7761f0 (B05, nobody at the laptop, no underrun): the level is as sent again, also for a live stream. The laptop's only active output, chosen by name and then as the default while a sound plays: it pauses, keeps its place and goes on in RAW. The playhead was between 25 ms ahead of and 21 ms behind the sound over three plays; that RAW brings them closer is not confirmed (F-032).
- **Not tested:** a second output, unplugging, a change of the default device, sleep and wake, a device without RAW, Bluetooth, other computers, macOS and Linux, a screen reader beside it.

## Findings to log

- F-032, amended. F-288, logged: a page of a large sorted table keeps other commands waiting; found while measuring the table search.

## Next steps

- [x] B05: the level in the real app (F-032).
- [x] B05: the playhead against the sound, and the only output chosen by name and as the default while playing (F-032).
- [x] B05: five minutes in RAW without an underrun or a silence (462ce430, F-032).
- [ ] B07-T11 (built-in speech): try it before and after the first sound. The control thread now uses COM in multithreaded mode, where cpal used the other one.
- [ ] A calibrated latency for each output of a device, not only for each device (06 §9).
- [ ] The owner: [unplug and change the device](../../engineering/manual-tests/a05-device-hotplug.md); the program now plays as the app does.
- [ ] OD-39.
