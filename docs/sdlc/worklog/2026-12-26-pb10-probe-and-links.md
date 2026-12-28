# 2026-12-26: PB-10 counts only the app, and the link check asks once

> **Date(s):** 2026-12-26. **Phase:** B05-T07 and maintenance. **Author:** maintenance session, written by an AI agent (Claude), coordinated by the coordinator session; no pushes.
> **Related:** [worklog conventions](README.md) · [memory soak](2026-12-06-b05-t07-memory-soak.md) · [F-231 and F-257](../../research-paper/findings-log.md)

## Context and phase

- Phase: B05-T07 — [roadmap entry](../../planning/roadmap.md)
- Starting point: the smoke run counted its own PowerShell as part of the app, and `docs / external-links` hit its 15-minute limit in several runs of the day.

## What was done

- **Memory probe.** The sampler starts the listing tool itself, keeps its process ID, and leaves out that process and everything under it. A PowerShell that the app starts for another reason still counts. The report has `probeExcluded` and `judgedMedianBytes`; the peak is still what is judged.
- **The 727.0 MB row** has a note that it can include the probe. No logged figure was changed.
- **Link check.** The cause and the measurements are in F-257. The job now checks each address once, stops after 8 minutes and says which sites had not answered.

## Checked

| Check | Result |
|---|---|
| `memory.rs` alone, with `rustc --test` and clippy (Windows) | 7 tests pass, no warnings |
| `smoke.rs` and the desktop crate | Not compiled |
| Script tests (`python -m unittest`) | 51 pass |
| `external_links.py` on the real links | 988 links in 109 s |
| `external_links.py` stopped by its deadline | On a local server: it stops and names the site |
| The changed `docs.yml` job | Not run: it needs a push |

## Next steps

- [ ] Compile the desktop crate and run its tests (AXONOTE).
- [x] The two PB-10 runs for v0.4.0 (1M rows, 300 s, with and without `--skip-dense`), after this change: [done](2026-12-28-b05-t07-pb10-private-memory.md).
- [ ] Look at the first CI run of `external-links`: its duration, and whether GitHub answers 429 there.
