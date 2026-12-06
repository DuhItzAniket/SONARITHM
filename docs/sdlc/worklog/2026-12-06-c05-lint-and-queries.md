# 2026-12-06: C05 the lint pass, change points on trends, and nav_query statistics

> **Date(s):** 2026-11-28 to 2026-12-06. **Phase:** C05. **Author:** project lead, written by an AI agent (Claude Code), reviewed by @DuhItzAniket.
> **Related:** [worklog conventions](README.md) · [ADR-0032](../../decisions/0032-the-lint-pass.md) · [ADR-0031](../../decisions/0031-echometric-numerics.md) · [ADR-0017](../../decisions/0017-ipc-protocol-v1.md) · [earlier worklog](2026-11-28-c05-echometric-batch.md)

## Context and phase

- **Phase:** C05, the ECHOMETRIC lane, offline mode (no pushes or PRs; integration is local on `local/integration`).
- **Branches:** stacked as `c05-changepoint-linear` → `c05-t07-lint-2` → `c05-t06-nav-query`. The last is rebased onto `local/integration` at 89891330 (step 4).

## What was done

- **The change points on trends ([F-261](../../research-paper/findings-log.md)):** `changepoints` removes a straight trend before PELT. PELT's own penalised cost chooses the slope. A ramp is no longer cut into a staircase.
- **C05-T07, the lint pass (ADR-0032):**
  - ECHOMETRIC's linter now emits `SNR-LINT-001` to `007`.
  - NUMISONA's moved codes stay registered as retired, and each points to its successor.
  - `sonarithm lint` compiles with navigation.
  - The Score is byte-identical with and without lint.
- **C05-T06, nav_query statistics:**
  - `NavQuery` gains mean, median, mode, standard deviation, sum and count.
  - ECHOMETRIC computes them through `sonarithm::query`, and AUDAXIS words them.
- **The #520 re-check fixes:**
  1. An insight's estimate count covers its points in play order. The test case is an out-of-order series.
  2. An audify track always analyses and navigates its default series. Before, a `loudness` field would replace it.
  3. A periodicity insight's lag is said in points ("every 7 points"), never in the series' unit.

## What is built and what is not

| Work | State |
|---|---|
| F-261 and C05-T07, including the CLI change | **Built.** Tier 1 green at e484eb66 (980/980 tests); codes regenerated. |
| C05-T06 nav_query statistics (61a7aeef before the rebase) | **Not built.** |
| Fixes 1 to 3 (d2220180, dd034a0a, f723fcfe before the rebase) | **Not built.** |

- **Partial checks after the rebase:**
  - `cargo fmt --all` has been applied and committed.
  - Codegen did not finish: the run was stopped when the usage limit neared.
  - Clippy, nextest, the desktop typecheck and the codes check have not run on the T06 work.

## Next steps

- [ ] Run codegen (`protocol.ts` gains the six `NavQuery` variants), the desktop typecheck (the mock host may need cases) and Tier 1 on `c05-t06-nav-query`. Owner: ECHOMETRIC lane, in a builder slot.
- [ ] Rebase again once Lane U's step 6 lands on `local/integration`.
- [ ] Integration step 5 (the T07 cherry-picks) and step 7 (T06), with the integration token.
- [ ] A CHANGELOG entry for the statistics when the desktop query menu offers them.
