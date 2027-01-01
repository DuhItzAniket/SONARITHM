# 2026-12-28: why the macOS stream soak is red (F-332)

> **Date(s):** 2026-12-28 to 2027-01-01. **Phase:** B06, A05. **Author:** AXONOTE session, written by an AI agent, not yet reviewed.
> **Related:** [testing strategy §9.3](../../engineering/testing-strategy.md), F-332, F-313, F-041

## Context and phase

- The nightly `stream-soak` failed on macOS on 27 December: the playhead was 10 s behind the data. Branch `f332-null-output-counts`, from `batch/next` at 7d946254.

## What was done

- `NullTimes`: the null output counts its xruns by cause, a late wake or a slow render, and says what share of real time it reached. Both soaks print it. What an xrun is did not change, and no limit moved.
- The null output makes up a late wake of up to 200 ms: it keeps its timetable and renders the blocks that are due at once. A longer wake and a slow render stay lost. The soaks say how much was made up, and that a run on the null output says nothing about gaps in a real device's sound. The coordinator approved the wording on 2026-12-28.
- Two runs on a GitHub Mac with a temporary branch and workflow: one before the repair, 120 s of each soak, and one with it, 120 and 300 s. The branch is deleted; the histogram and the bare sleeps that the first one also printed are not in this branch.

## Results

- On macOS the thread wakes late, and rendering is fast enough: 3,521 xruns after a late wake and none after a slow render in the stream soak. The numbers are in F-332.
- With the repair the stream soak passes there, strictly: 100.0 % of real time, no break, no row lost, the playhead at most 2.75 s behind. The allocation soak reaches 97.9 %.

## Checks

On Windows: the tests of `sonarithm-audio` (43 passed), `sonarithm-app` (453) and the command line (36), clippy for the three, rustdoc, and both soaks. A new test of the app gets 195 ms of sound at once about every second: every row is heard once and in order, and no window is refused.

- **Not tested:** any real output on a Mac.

## Next steps

- [ ] The first night of `stream-soak` and `alloc-soak` on macOS with this in `main`.
