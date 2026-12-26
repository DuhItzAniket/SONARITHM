# 2026-12-26: Controls the app core had and nobody could reach

> **Date(s):** 2026-12-26. **Phase:** B05 (with B01-T05, B02 and B04-T04 code). **Author:** PLOTSONA session, written by an AI agent, not yet reviewed.
> **Related:** `apps/desktop/test/reachability.test.ts`, [ADR-0017](../../decisions/0017-ipc-protocol-v1.md), [keyboard §5.3](../../design/keyboard-and-navigation.md)

## Context and phase

- The reachability test found commands that no control sends. The coordinator asked for three of the missing controls, and for two compiles that could end live sound to wait. Branch `missing-controls`, frontend only.

## What was done

- **Two more compiles wait for live sound.** The one after Relink and the one after saving a project with a SoundFont went straight to the app core, which ends live sound. They now go through `src/spec/recompile.ts`, with words of their own, since no correction was made.
- **Playback speed (FR-050).** A menu in the transport toolbar, `transport.faster`, `transport.slower` and `transport.normalSpeed`. `MenuButton` in `@sonarithm/ui` can now set one value and can be unavailable with a reason.
- **Theme (design-language §5.4).** The setting and the styles existed; nothing set `data-theme`, so only the system's choice was ever shown. Preferences has the choice, and `src/app/theme.ts` applies it at the start and after a change.

## Problems and how they were solved

| Problem | Cause | Resolution |
|---|---|---|
| The Speed menu opened by itself when live sound ended | a press while it was unavailable took effect once the menu was no longer held closed | the menu's open state is always the component's own |
| The playhead could not be built in the UI alone | the plot's x axis is data and the playhead is Score time; only the compiled Score knows which row plays when | `playhead_map`, a small reply from the app core (branch `playhead`) |
| Playback that loops ran past the end of the loop on the clock until the next anchor, up to 2 s | the clock did not know the loop | it goes round with it, latency included |
| The plot was drawn again at every render of the app, every 2 s while playing | its series was a new array each time | the array is kept while the data are the same |

## Next steps

- [x] The playhead in the plot (B04-T04), branch `playhead`. The Rust was written without a build and compiled unchanged by the AXONOTE session, which ran its tests on Windows.
- [ ] See the playhead against real sound in the app, with a calibrated latency (the browser tests use the mock host).
- [ ] The steps of the playback speed are a proposal; check them with listeners (B07).
