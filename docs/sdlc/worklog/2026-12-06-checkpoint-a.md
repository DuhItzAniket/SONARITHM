# 2026-12-06: Checkpoint A, the full local gate (Tier 2) on local/integration

> **Date(s):** 2026-12-06. **Phase:** maintenance (offline integration). **Author:** maint-decisions session, written by an AI agent.
> **Related:** [worklog conventions](README.md) · [ADR-0034](../../decisions/0034-msrv-1-89.md)

## Context and phase

- Since 2026-12-06 the project works offline: no pushes, pull requests or GitHub Actions. Lanes merge into the local branch `local/integration`, and the local gate stands in for CI. Checkpoint A is the first full gate on it, after #520, #505 and B05's T02 and T05 merged, and after the `cargo deny` fix (calamine 0.39, core MSRV 1.89).
- **Commit tested:** `4359795c664495a38a8403aef22cc8d3e4366299` (local/integration), detached-equivalent branch `local/int-checkpoint-a`.
- **Machine:** HW-01 (Windows 11, i7-14650HX, 16 GB), shared with one other build lane; `CARGO_BUILD_JOBS=4`.
- **Run:** 2026-12-06 05:58 to 07:43 IST (1 h 45 min, cold target directory).

## Results (Tier 2 of the offline plan, steps 1 to 13)

| Step | Command (abridged) | Result |
|---|---|---|
| 1 | `pnpm install --frozen-lockfile`; `pnpm -C apps/desktop build` | Pass |
| 2 | `cargo xtask ci` (fmt, clippy including desktop, nextest, doctests, rustdoc `-D warnings`, wasm32, deny, check-deps) | Pass: 1443 tests passed, 7 skipped; "All local CI checks passed" (13 min) |
| 3 | `cargo xtask citation --check`; `cargo xtask codegen`; `git status --porcelain` | Pass: nothing regenerated |
| 4 | `cargo hack check --rust-version --workspace --exclude sonarithm-desktop --all-targets --locked` | Pass at Rust 1.89 (ADR-0034) |
| 5 | `xtask golden`; `xtask golden --render-set renders/windows-local` | Pass: every case identical, at blocks 64 and 1024 too |
| 6 | `no_alloc` (render), `no_alloc_device` (audio, `count-allocations`), 60 s null-backend soak `--strict` | Pass: 0 allocating callbacks, 0 late callbacks, 0 faults (soak ran: 4.9 GB RAM free; see observation 1) |
| 7 | `xtask gallery --check`; the CLI renders the 5 gallery specs to FLAC | Pass |
| 8 | Chart-accuracy report (`cargo test -p sonarithm-plotsona --lib accuracy`) | Pass |
| 9 | Desktop: clippy, tests, `tauri build --debug --no-bundle`, `--smoke`, UIA check | Pass: UIA 3 expected elements found, 43 in the tree |
| 10 | `test:stories`, `test:seeded`, `test:perf` (report only), E2E chromium and webkit | Pass: chromium 103 passed, webkit 103 passed (see observation 2). Firefox not run: it cannot launch on this PC |
| 11 | npm licences (`npm_licences.py`) | Pass: 535 packages allowed, 38 shipped |
| 12 | lychee (offline, with fragments, all Markdown); markdownlint-cli2 | Pass: 0 link errors; 214 files, 0 issues. `reuse lint` not run (not installed) |
| 13 | 2-minute fuzz of the 19 targets that run on Windows (`Cargo.lock` changed); `xlsx_read` and `columnar_read` skipped on Windows | Pass: 19 of 19 ran to time with no crash or leak |
| 14 | network-deny | Not run: the owner's step, from an elevated shell |

**Verdict: checkpoint A is green.** No step failed, so no new finding records a failure.

## Observations (not failures)

1. **The null-backend soak counted xruns.** 23 xruns in 60 s (22,494 callbacks), with 0 late callbacks and 0 allocating callbacks, so `--strict` passed. It was a debug build, with the other lane's build running on the same CPU. PB budgets are measured on a release build of a real device, so this is not a PB result; worth one quiet-machine release run to confirm the null backend's xrun count is 0 there.
2. **One lazy chunk failed to load in WebKit, and the test still passed.** During `e2e/spec.spec.ts` (after `the_diagnostics_tab_lists_only_the_text_in_the_editor`), Vite logged `TypeError: Importing a module script failed`, and React reported that `ChunkBoundary` caught it. The run counted 103 passed, 0 flaky. No finding records this chunk-loading race yet (F-228 is the related WebKit tab-panel focus finding, not this one); if it recurs, a test should assert that the chunk boundary never shows its failure text in a passing run.

## What GitHub still has to provide

macOS and Linux, Firefox, the visual baselines, nightly-length fuzzing, the PR fuzz on Linux (where `xlsx_read` and `columnar_read` run), and the network-deny check.

## Next steps

- [ ] Integrator: fast-forward local/integration over this entry.
- [ ] Owner: network-deny (`cargo xtask network-deny --self-test; cargo xtask network-deny`, elevated).
- [ ] Optional: a release-build null soak on a quiet machine (observation 1).
