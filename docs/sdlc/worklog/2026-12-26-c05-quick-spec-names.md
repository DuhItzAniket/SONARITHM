# 2026-12-26: "Choose what to hear" on real data: names, functions and zero

> **Date(s):** 2026-12-26. **Phase:** B05 follow-up (C03-T08c and A06 code). **Author:** ECHOMETRIC lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md) · [Choose what to hear](2026-12-26-choose-what-to-hear.md)

## Context and phase

- `spec_quick` could not be reached until "Choose what to hear" got its dialog. The first run of the real app on a real CSV (Lane U) and a test written for the live setup then found four faults in code that had passed its tests for weeks.

## What was done

- **Names.** The track got the column's name as its ID, so `Temp (°C)`, `co2 ppm` and `2nd` failed with `SNR-SPEC-012`. `sonarithm_spec::track_id` now makes a valid ID from any name: a valid name stays as it is, and a name that loses letters gets a digest, so a filter on one column never follows another. What people hear and read is the column's own name (`track_name`).
- **Functions.** A function played 1,000 tones for 335 seconds. Its quick spec is now the facade's own function spec: one glide of 8 seconds (04 §6.3). It stays a glide whatever marks the profile prefers, because that many tones in 8 seconds would blur (SDR-19).
- **Zero.** "-0" is gone where numbers become text, in Rust and TypeScript ([12](../../architecture/12-cross-cutting-concerns.md)).
- **Title.** The dataset is called by its file's name or the function's expression, not "quick".

## Results

- 1,725 workspace tests, golden audio (17 cases) and replication (129 files) pass unchanged. One snapshot moved: a quick spec's name.
- The command line and Python give the same Score hash for `x^3 - 3*x`, 8.0 seconds long. The app's glide and cues equal the facade's, event by event.
- **Memory.** The smoke run's 638 MB against 523 MB in the morning is noise. Two runs each: 515 and 695 MB for the morning's build, 775 and 499 MB for this one. The app's process stays at 15 to 19 MB; one WebView process caught by two or three samples makes the difference. The sum also counts the PowerShell that measures it, 59 to 137 MB.

## Next steps

- [ ] The smoke run's memory: leave the measuring process out of the sum, and take more samples (B05-T07's code). The PB-10 rows logged so far may include it.
