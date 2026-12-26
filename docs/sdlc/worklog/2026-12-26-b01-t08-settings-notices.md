# 2026-12-26: B01-T08, settings notices reach the page

> **Date(s):** 2026-12-26. **Phase:** B01. **Author:** AXONOTE lane, written by an AI agent (Claude), coordinated by the coordinator session; offline mode (no pushes, no PRs).
> **Related:** [worklog conventions](README.md)

## Context and phase

- Phase: B01 — [roadmap entry](../../planning/roadmap.md)
- Starting point: [F-239](../../research-paper/findings-log.md). The app core sent `settings_notice` when settings were damaged, came from a newer version or were replaced, or a key was refused, and nothing in the UI read it. The notices of the start were sent before any page listened.
- Written without a build slot, then built the same day on the merged batch (18d88003).

## What was done

- **`settings_notices`**, a new command: the app core holds the notices until the page asks, then sends later ones as events. Each has a `notice` with a `kind`, and `ui.ftl` has a sentence for each.
- **A settings file that cannot be used is kept** as `settings.damaged.json` before anything replaces it, at most five, each read back before it gets its name.
- **A file that cannot be read is not a damaged one.** It is tried again for up to 450 ms, then left alone for the session.
- **Changes that cannot be saved apply until the app closes** (its own commit), and that is said once.
- A profile's refused keys are all named, not only the first.

## Decisions

| Decision | Why | Record |
|---|---|---|
| A command of its own, not a list in the reply to `settings_get` | The host sends `settings_get` before the page exists and would have taken the notices | [ADR-0017 "Settings notices"](../../decisions/0017-ipc-protocol-v1.md#settings-notices) |
| A file with a field or value this version cannot use falls back to the last good copy, as a damaged one does | Before, it went to the defaults although a good copy was there | The same section |
| What is on the disk decides at each save, not what was there at the start | Another copy of the app or an editor may have written the file since | No ADR needed: local choice |

## Built and tested on Windows

- It compiled at the first build. Clippy found three lints in tests, now fixed.
- `sonarithm-app` and `sonarithm-i18n`: 349 tests passed, 2 skipped. The test that locks the file for a moment passed 30 times in a row.
- With saving put back before applying, three of the new tests fail, so they do catch F-286.
- Not checked: macOS, Linux, the other crates' tests, the browser tests, and the desktop app itself.

## Findings to log

- F-286: a settings file the app could not use was overwritten without a copy, and one from a newer version left speech impossible to turn off — [findings log](../../research-paper/findings-log.md)

## Next steps

- [x] The page's reader and the mock host (PLOTSONA, branch `settings-notices-reader`): `src/settings/`, unit tests for the order of reply and events and for a repeated mount, and `settings-notices.spec.ts` in Chromium and WebKit. The two entries in `reachability.test.ts` are gone.
- [ ] Hear the notices with a screen reader, at the start and after a failed save.
