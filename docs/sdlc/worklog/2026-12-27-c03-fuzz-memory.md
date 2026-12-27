# 2026-12-27: Why the nightly fuzzing of expressions failed (C03)

> **Date(s):** 2026-12-27. **Phase:** C03. **Author:** ECHOMETRIC session, written by an AI agent, not yet reviewed.
> **Related:** [F-315](../../research-paper/findings-log.md), [testing-strategy §7](../../engineering/testing-strategy.md)

## Context and phase

- `expr_parse` had failed every night since 2026-10-31. Branch `fuzz-expr-parse`, from 9ceab3cb.

## What was done

- The logs of all 56 failing nights were sorted by cause, and the 46 inputs they hold were run on today's code: no panic, little memory.
- The nightly job and the pull-request job give this target shorter call stacks and a smaller store of freed blocks. Its memory limit is unchanged.
- The target checks the memory of each input, and a test does the same for the hardest expressions.

## Decisions

| Decision | Why | Record |
|---|---|---|
| Not a higher limit | memory rises without end, so any limit is reached | F-315 |
| Only for `expr_parse` | the other targets pass, and a larger store of freed blocks finds more misuse of memory | testing-strategy §7 |

## Findings to log

- F-315, logged.
- F-316, logged: what a person can reach through "New function…" is not the parser but the search for features, which has no limit of its own. Found by reading and measured in a release build.

## Next steps

- [ ] Look at the first nightly run with the options, on Linux.
- [x] F-316, done in [the next entry](2026-12-27-c03-function-limits.md): a limit for the feature search, and an honest word when a list is cut or a scan stops. It changes what some functions report, so it needs approval.
