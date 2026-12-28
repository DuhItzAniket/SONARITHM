# 2026-12-28: PB-10 on private memory

> **Date(s):** 2026-12-28. **Phase:** B05-T07. **Author:** B05 UI session, written by an AI agent.
> **Related:** [worklog conventions](README.md) · [12 §8](../../architecture/12-cross-cutting-concerns.md#8-performance-budgets) · [F-231](../../research-paper/findings-log.md) · [the first run](2026-12-06-b05-t07-memory-soak.md)

## Goals

- The two PB-10 runs that v0.4.0 was waiting for: a million rows, held for 300 s, with and without the dense plot of PB-08.

## Conditions

- Release build of 2db0dea1, with the identifier of the test profile. WebView2 159.0.4402.78. The null audio device, so no sound.
- HW-01, on mains power, nobody at it, no build or browser test running. Eight Claude sessions and a browser were open. Free memory: 3,859 MB before the first run and 3,266 MB at its lowest; 5,089 and 4,180 MB for the second.
- The app's window lay above the others without having the focus, because a covered page may be slowed down.
- One run of each kind.

## Results

| MB (10^6 bytes) | All checks | Without the dense plot |
|---|---|---|
| **Private memory of the whole app, peak (judged, budget 500)** | **445.1** | **396.1** |
| The same, median of 89 samples | 374.9 | 357.6 |
| Private memory that was resident, peak | 234.9 | 197.9 |
| Working sets, peak | 604.5 | 525.8 |
| The host alone: private, working set | 67.3, 91.7 | 67.0, 90.9 |

A second sampler, not started by the app, read the private memory of each process every 5 s. It has no part in the figures above. Its highest total was 449 MB in the first run, 4 MB more than the app's own sampler caught:

| MB, peak / median | All checks | Without the dense plot |
|---|---|---|
| GPU process | 236 / 203 | 189 / 187 |
| Renderer (the page) | 101 / 48 | 82 / 46 |
| Host (app core and dataset) | 67 / 67 | 67 / 67 |
| WebView2's browser process | 38 / 36 | 37 / 35 |
| Its three helpers together | about 23 / 22 | about 23 / 22 |

- **When:** the peak is in the first minute, during the checks. From about the 55th second on, the first run stays at 370 to 380 MB, without growing.
- **What holds it:** the GPU process holds about half of it, and only about 30 MB of that was resident (median). The page's own JavaScript heap was 11.9 MB.
- **The dense plot** costs 49 MB at the peak and 17 MB in the median.

**Other budgets in the same runs, both over:**

| Budget | Now | 2026-12-06 | Budget |
|---|---|---|---|
| PB-08, scripting per redraw of 1M points, p95 | 9.2 ms | 8.0 ms | 8 ms |
| PB-09, a view of 2.4 MB, p95 | 35.6 and 38.1 ms | 29.6 ms | 30 ms, set for 1 MB |

Whether they got slower or the busy laptop did it was not looked into: WebView2 is a newer version, and more programs were open.

## What it does not show

- **Reference hardware.** 12 §8 asks for a second look on reference-class hardware when a result on this laptop is above half of a budget. 445.1 MB is 89 %. The GPU process depends on the graphics driver.
- Real use: the runs read a table and one plot. No sound was compiled, no chart or project was open.
- macOS and Linux.

## Next steps

- [ ] Whether PB-10 counts as met for v0.4.0 without the reference hardware (coordinator).
- [ ] PB-08 and PB-09 again on a quiet laptop.
