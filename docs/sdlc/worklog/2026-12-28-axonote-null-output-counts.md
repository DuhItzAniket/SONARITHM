# 2026-12-28: why the macOS stream soak is red (F-332)

> **Date(s):** 2026-12-28. **Phase:** B06, A05. **Author:** AXONOTE session, written by an AI agent, not yet reviewed.
> **Related:** [testing strategy §9.3](../../engineering/testing-strategy.md), F-332, F-313, F-041

## Context and phase

- The nightly `stream-soak` failed on macOS on 27 December: the playhead was 10 s behind the data. Branch `f332-null-output-counts`, from `batch/next` at 7d946254.

## What was done

- `NullTimes`: the null output counts its xruns by cause, a late wake or a slow render, and says what share of real time it reached. Both soaks print it. What an xrun is did not change, and no limit moved.
- One run on a GitHub Mac with a temporary branch and workflow, 120 s of each soak. The branch is deleted; the histogram and the bare sleeps it also printed are not in this branch.

## Results

- On macOS the thread wakes late, and rendering is fast enough: 3,521 xruns after a late wake and none after a slow render in the stream soak. The numbers are in F-332.

## Checks

On Windows: the tests of `sonarithm-audio` (40 passed, 5 skipped), clippy for it and `sonarithm-app`, rustdoc, and both soaks for 20 and 30 s.

- **Not tested:** any real output on a Mac.

## Next steps

- The null output makes up a late wake, up to a stated length. The wording is with the coordinator. Until then the macOS job stays red.
