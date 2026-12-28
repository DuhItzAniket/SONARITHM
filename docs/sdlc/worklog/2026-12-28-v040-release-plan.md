# 2026-12-28: how the desktop preview v0.4.0 gets to people (B05-T08)

> **Date(s):** 2026-12-28. **Phase:** B05. **Author:** maintenance session, written by an AI agent, not yet reviewed.
> **Related:** [plan](../releases/v0.4.0-plan.md) · [release process](../../engineering/release-process.md#desktop-preview)

## Context

No workflow took the desktop app from `main` to a release. The plan says what is missing, what the owner does, and what cannot be undone. Nothing in it is carried out.

## What was done

- **The plan**, from the workflows, the repository's settings, crates.io, PyPI and the log of a nightly run.
- **`release-desktop.yml`**, by hand only: calls `desktop-nightly.yml` without a cache, verifies the attestations, and makes a draft pre-release on request. Tests keep it at a draft, and its tag away from `v*`, which would publish on PyPI.
- **Licence notices in the bundles.** They held none, though the policy asked for them. `desktop_release.py` adds the npm packages, the fonts and the WebView2 loader to cargo-about's page, and the nightly compares the installed files with it.

## Checks

The tests of the CI scripts (64, 10 of them new) with Python 3.11 and 3.14; the notices from the real npm report (38 packages); the release text from the notes draft; the two workflow files as YAML (keys, pinned actions, references between jobs and steps, the syntax of the scripts). Not run: any workflow, cargo-about on the desktop app, a bundle with the notices.

**On GitHub (#566):** cargo-about accepts every crate of the desktop app. The installed app holds the notices and both licence files on Windows, macOS and Linux, and passes the smoke test and the network check. The first push failed the REUSE check: the text of BSD-3-Clause was missing in `LICENSES/`.

**With the version 0.4.0** (Windows, branch `release-v040`): 1,581 tests of the 13 crates that read or show the version and of `xtask` passed, 6 skipped; codegen changes no file; the replication gallery's 129 files match; `cargo xtask citation` passes, and its command for the release day changes only the date. Not run there: the desktop host and the Python module.

## Next steps

- [ ] The owner's go, and the question of the Linux file ([plan](../releases/v0.4.0-plan.md#linux)).
- [ ] The first runs prove what the [plan lists](../releases/v0.4.0-plan.md#5-what-the-coordinator-can-do-after-the-go).
- [ ] After v0.4.0: a view of the licences and the version in the app, and notices in the Python wheels.
