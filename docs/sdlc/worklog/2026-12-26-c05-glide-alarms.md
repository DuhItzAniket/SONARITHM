# 2026-12-26: every configured alarm sounds, or says why it cannot

> **Date(s):** 2026-12-26. **Phase:** C05 (B06-T04 code). **Author:** ECHOMETRIC lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md) · [spoken alarms](2026-12-26-c05-spoken-alarms.md) · [F-265](../../research-paper/findings-log.md)

## Context and phase

- Phase: C05 — [roadmap entry](../../planning/roadmap.md)
- Starting point: a person who set an alarm on a series played as a glide got a calm landmark instead, and nothing said so.

## What was done

- **The failing tests came first.** They confirmed F-265: on a glide and on an audification the alarm was only an `E-LANDMARK`.
- **The fix.** Where no note plays a configured alarm's first row, SONOTRACE takes its time from the insight's marker. The alarm then sounds, brightens the bed and is spoken. Every other event is as before, landmark included.
- **A second silent case.** An alarm whose detector is not in `analysis.detect` never runs. The spec check now warns (`SNR-SPEC-048`), in every mode, for `high` alarms only.
- **Tests.** Notes, a glide and an audification; an event without an alarm keeps its landmark; the live session of the spoken alarms played as glides, which fails without the fix; the warning's place, text and exceptions.

## Results

@@RESULTS@@

## Next steps

- [ ] C05-T13: an audification whose filter leaves gaps has no insight times, so its alarms stay silent (ECHOMETRIC lane).
- [ ] The app-core part of "Listen live" (ECHOMETRIC lane).
