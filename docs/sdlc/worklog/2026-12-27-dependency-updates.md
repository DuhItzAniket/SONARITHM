# 2026-12-27: Dependency updates of December in one branch

> **Date(s):** 2026-12-26 and 2026-12-27. **Phase:** maintenance. **Author:** maintenance session, written by an AI agent, not yet reviewed.
> **Related:** [supply chain and licensing](../../engineering/supply-chain-and-licensing.md) · [F-226](../../research-paper/findings-log.md) · [OD-36](../../planning/open-decisions.md) · [#487](https://github.com/DuhItzAniket/SONARITHM/issues/487)

## Context and phase

- Twelve Dependabot pull requests and nine open alerts had collected while the feature work went first. One branch, `deps-2026-12`, combines them on top of [#547](https://github.com/DuhItzAniket/SONARITHM/pull/547).

## What was done

| Dependabot | Update | In the branch |
|---|---|---|
| #532 | cross-spawn 7.1.2 | Yes. Closes alerts 9, 10 and 15 |
| #536 | vite 8.3.7 in the tauri-webview spike | Yes. Closes alerts 11 and 12 |
| #539 | ws 8.23.4 | Yes. Closes alert 8 |
| #527 | cookie 0.18.3 in the tauri-webview spike | Yes. Closes alert 6 |
| #538 | postcss-selector-parser 7.2.1 | Yes. Closes alert 14 |
| none | minimatch 11.0.10 and semver 7.8.6 and 6.3.2 | Added. minimatch closes alert 7 |
| #540 | nine GitHub Actions | Yes |
| #529 | Vitest 5.1.2 | Yes |
| #541 | 21 npm packages | 18 of them. The three Tauri packages stay at 2.12 and 2.8 |
| #544 | seven Rust crates | Yes |
| #525 | jiff 1.0 | Yes, at 1.0.3. The table's timestamps needed a repair, or 9999-12-31 would have been shown as missing (F-289) |
| #523 | Stylelint 18.2 | Yes, with argparse's PSF-2.0 (OD-36) |
| #526 | wasapi 0.27 | No |

- The workaround for the Firefox crash is gone, in a commit of its own (F-226).
- Checked on the Windows development PC, without a Rust build: `cargo deny check`, the npm licence check, every lockfile, lint, types, 367 unit tests, all 376 Chromium browser tests, the 76 story tests in each of the four themes, and the seeded axe violation. All pass. `pnpm audit` finds nothing.
- The Rust run (AXONOTE, on 3476f2ad, Windows) passes: 1,997 workspace tests with the desktop host (9 skipped), 15 doctests, the no-allocation test, WebAssembly, 25 packages on Rust 1.89, 28 Python tests, clippy and formatting. The 51 golden cases and the 129 gallery files are identical.

## Decisions

| Decision | Why | Record |
|---|---|---|
| The Tauri npm packages wait | their minor version must match the Rust crates, and `tauri` 2.13 needs Rust 1.92 and `tauri-plugin-dialog` 2.9 needs 1.94, while the desktop crate declares 1.90 | the npm commit |
| wasapi 0.27 waits | the backend is being changed for RAW mode, and its tests need a real device | #526 |

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| ESLint failed on `mock-live.ts` after the move | typescript-eslint 8.76 finds more null checks that an optional chain replaces | written as an optional chain; the behaviour is the same |

## Next steps

- [ ] See the first night of the new `desktop-msrv` job pass. It checks the desktop crate with Rust 1.90, the version it declares. Until then nothing has: this run and the checks of pull requests build it with 1.99. None of its 667 locked packages declares a higher version; 176 declare none.
- [x] Firefox and WebKit, the stories and the screenshots in CI's image, now with Playwright 1.66.1: all passed in #548, 376 tests in Firefox without a crash. #487 is closed (F-226).
- [x] The nine alerts are closed: GitHub shows no open one after the merge (924efd1d, 2026-12-27).
- [ ] Tauri 2.13, npm and Rust together, once the desktop crate may need Rust 1.94 (B01-T10).
