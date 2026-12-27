# 2026-12-27: Dependabot's pull requests after #552

> **Date(s):** 2026-12-27. **Phase:** maintenance. **Author:** maintenance session, written by an AI agent, not yet reviewed.
> **Related:** [jiff and install-action](2026-12-27-jiff-install-action.md) · [the updates of December](2026-12-27-dependency-updates.md) · [ADR-0013](../../decisions/0013-determinism-and-provenance.md) · [#553](https://github.com/DuhItzAniket/SONARITHM/pull/553) · [#554](https://github.com/DuhItzAniket/SONARITHM/pull/554)

## Context and phase

- Dependabot opened #553 to #557 after [#552](https://github.com/DuhItzAniket/SONARITHM/pull/552) was merged. #527, #532 and #536 were still open.

## What was done

- **rand_chacha 0.10.0 to 0.10.1** (#553), in the workspace's lockfile and in the seven fuzz lockfiles that hold it. The other update of #553, jiff 1.1.1, was already in the batch.
- **@tauri-apps/api 2.12.4 to 2.12.5 and @tauri-apps/cli 2.12.4 to 2.12.6** (#554). They are the last 2.12 releases. The Rust side has `tauri` 2.12.7, the last 2.12 release there, so both sides stay on the same minor version.
- **#527 (cookie), #532 (cross-spawn) and #536 (vite in the spike) need no change.** Main has had their versions since #548, in the same lockfiles, and GitHub counts the alerts as fixed. Dependabot closed other pull requests in runs of its own after the merge; its list shows no such run for these three. Why is not known.
- **#555 to #557 (Storybook 11) are not taken.** Each moves one package, and each of those needs `storybook` 11, which none of them brings.

## Do the same seeds give the same numbers?

Yes. rand_chacha is behind all our seeded random numbers (SDR-02), so this was checked in four ways:

- The only change in the code is in `get_word_pos`, which we do not call.
- A program outside the repository ran our own `TrackRng` and the generator itself with both versions: 298,024,496 numbers, all identical. They come from 10,007 seeds with 19 names each, one stream of 200 million numbers, and 200,000 random keys with draws of different sizes.
- The replication gallery: 91 specs rendered, all 129 generated files match, among them the checksums of the audio.
- The golden audio is identical in all 18 cases, also in blocks of 64 and 1024, and no Score snapshot changed.

## Checks

On the Windows development PC, all passing: 1,474 Rust tests in the 13 crates that draw random numbers or hold snapshots (6 skipped), `cargo deny check`, the npm licence check (468 packages, no new licence), types, 373 frontend unit tests, the build of the UI, and all 505 browser tests in Chromium, which run on the `mockIPC` of the new Tauri package.

Not checked: Linux and macOS, Firefox and WebKit, a build or an installer made with the new Tauri CLI, the real app, and the fuzz targets (their lockfiles resolve, they were not built).

## Next steps

- [ ] See the `desktop` job build the app with the new Tauri CLI, and the next nightly its installers.
- [x] Close #527, #532 and #536 by hand: done on 2026-12-27, with #555 to #557.
- [ ] Storybook 11 in a step of its own, after v0.4.0 (B02-T12). Dependabot now groups its packages, so the next update comes as one pull request.
