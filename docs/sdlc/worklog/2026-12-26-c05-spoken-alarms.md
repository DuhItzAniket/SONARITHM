# 2026-12-26: a live stream's alarms are spoken

> **Date(s):** 2026-12-26. **Phase:** C05 (B06-T04, B06-T05 and B03-T07 code). **Author:** ECHOMETRIC lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md) · [C05-T14 worklog](2026-12-26-c05-t14-excluded-cues.md) · [keyboard §9.1](../../design/keyboard-and-navigation.md)

## Context and phase

- Phase: C05 — [roadmap entry](../../planning/roadmap.md)
- Starting point: `E-ALARM` had a documented text equivalent (keyboard §11) and a rule that true alarms are assertive (08 §4), but the app said no alarm of a Score.

## What was done

- **The text** names what happened, the series and the value with its unit, and qualifies an estimate (AUDAXIS's `Composer::alarm`).
- **When.** The transport says an alarm once its earcon has sounded. Windows overlap, so an alarm comes back in each one; it is said once. One found late, or skipped by a jump to the live edge, is said at once. One whose row has left a short window before the playhead comes to it is still said, and so is one from a window whose Score could not be swapped in. The first version dropped both; a live test with a window of 1.25 s showed the first.
- **Repeats.** While a condition stays on, its next alarms are logged and not spoken (`RateLimiter::alarm`). An alarm that self-voicing could not speak does not count as said.
- **One path.** The streams themselves make no alarm events, so an alarm cannot be announced twice.
- **Hidden streams.** Their notices now reach the announcement log. Before, they were only in an internal history.
- **Tests.** A real live session with speech off and a series taken out, where two conditions start at the same moment and one repeats; two alarms beside a position and a status text; a self-voicing engine that fails; a hidden stream that connects.

## Results

Built on Windows (HW-01), offline, on `c05-t14-excluded-cues` (`2e91c813`), then merged with the next batch (`14ce9501`), which changes no Rust.

| Check | Result |
|---|---|
| Workspace tests | 1,710 passed at `fd86cace`, 8 ignored; the app core's again after the last two fixes |
| Lints, rustdoc, doctests, dependency rules, licences | Pass |
| Generated files | Only the `muted` comment in the protocol's TypeScript |
| MSRV, WebAssembly build, locked fuzz manifests | Pass; the fuzz targets were not built or run |
| Golden audio and replication | Unchanged: all 17 cases identical at every block size, and all 129 files match |
| Allocation tests and the 60 s soak | No allocating or late callbacks |
| Desktop debug build, lints and tests; Python wheel and tests | Pass (31 and 28 tests); the app was not launched |
| Frontend types, lints and unit tests; E2E in headless Chromium and WebKit | Pass on the merged branch: 299 unit tests, 515 E2E tests |

## Decisions

| Decision | Why | Record |
|---|---|---|
| A standing alarm is spoken once, then logged (INFER) | It must not talk over the data in every window; `E-ALARM` still sounds each time | [keyboard §9.1](../../design/keyboard-and-navigation.md) |
| `muted` also marks these log-only texts | The log needs them, and no new field is needed | [ADR-0017](../../decisions/0017-ipc-protocol-v1.md) |
| R is unchanged | It is defined as the last announcement, whatever that was | [keyboard §5.4](../../design/keyboard-and-navigation.md) |

## Findings to log

- [F-265](../../research-paper/findings-log.md): an alarm on a glide or an audification makes no sound and no text.

## Next steps

- [ ] F-265, on its own branch, before the app gets a control for live monitoring (ECHOMETRIC lane).
- [ ] Ask users whether a condition that stays on for minutes needs a spoken reminder (B07 with HP-11).
