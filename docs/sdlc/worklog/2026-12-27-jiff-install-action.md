# 2026-12-27: jiff 1.1.1 and install-action 2.91.5

> **Date(s):** 2026-12-27. **Phase:** maintenance. **Author:** maintenance session, written by an AI agent, not yet reviewed.
> **Related:** [the updates of December](2026-12-27-dependency-updates.md) · [F-289](../../research-paper/findings-log.md) · [#549](https://github.com/DuhItzAniket/SONARITHM/pull/549) · [#550](https://github.com/DuhItzAniket/SONARITHM/pull/550)

## Context and phase

- Two of Dependabot's open pull requests, on one local branch for the batch after [#552](https://github.com/DuhItzAniket/SONARITHM/pull/552). #526 (wasapi 0.27) and #551 (Tauri 2.13, B01-T10) stay out.

## What was done

- **jiff 1.0.3 to 1.1.1** (#549), with jiff-core and jiff-static, in the workspace's lockfile and in the five fuzz lockfiles that hold it. Only these entries change. Dependabot's lockfile also moved two packages from syn 3 back to syn 2, and it left the fuzz lockfiles alone.
- **taiki-e/install-action 2.91.4 to 2.91.5** (#550), in all six places. Dependabot changed five; the sixth is the `desktop-msrv` job in `nightly.yml`. The pinned commit is the one the tag `v2.91.5` names in the action's own repository.

## Does anything behave differently?

- **jiff: not in what we use.** Only `sonarithm-data` calls it: it reads ISO dates (`Pieces`) and dates in a given format (`strtime::parse`), and it adds days or a duration to 1970-01-01 to write dates and times. The fixes of 1.1.0 and 1.1.1 are about rounding, time zones, differences between dates, and reading a `Timestamp` whose offset has a fraction of a second. We use none of these. One fix touches a function we call: a date plus a duration of more than 2,932,896 days no longer fails when the result is in the calendar. We count from 1970, where no date after it is further away.
- A program outside the repository ran our own functions with both versions and compared every result, because F-289 had passed all tests: 98,366,653 values, all identical, no panic. They are every day of the calendar and some beyond it, the start, the end and one moment of every day in the four units of Arrow's timestamps as far as each reaches, 8.7 million ISO texts and 12 million texts with formats, most of these two changed at random.
- **install-action: not for our tools.** `main.sh`, `action.yml` and the manifests of the seven tools we install are the same files in both versions. The release changes the versions of other tools.

## Checks

On the Windows development PC, all passing:

- 1,611 tests of `sonarithm-data` and the 17 packages that depend on it, the desktop host included (6 skipped). No Score snapshot changed.
- The golden audio is identical in all 17 cases, also in blocks of 64 and 1024.
- `cargo deny check`, `citation --check`, `check-deps`, the WebAssembly check, `sonarithm-data` on Rust 1.89, the version it declares, and the 54 tests of the CI scripts.

Not checked: Linux and macOS, the new action in a real run, the doctests, the Python tests, the fuzz targets (their lockfiles resolve, they were not built), and the gallery's audio files.

## Next steps

- [ ] See the first run of CI with the new action, and the first night of `desktop-msrv`.
- [ ] Close #550 and #553 when this is on main, if Dependabot does not. #553 replaced #549 ([entry](2026-12-27-dependabot-after-552.md)).
