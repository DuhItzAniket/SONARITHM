# 2026-12-28: how the desktop preview v0.4.0 gets to people (B05-T08)

> **Date(s):** 2026-12-28. **Phase:** B05. **Author:** maintenance session, written by an AI agent, not yet reviewed.
> **Related:** [plan](../releases/v0.4.0-plan.md) · [release process](../../engineering/release-process.md#desktop-preview)

## Context

No workflow took the desktop app from `main` to a release. The plan says what is missing, what the owner does, and what cannot be undone. It was carried out on the same day (below).

## What was done

- **The plan**, from the workflows, the repository's settings, crates.io, PyPI and the log of a nightly run.
- **`release-desktop.yml`**, by hand only: calls `desktop-nightly.yml` without a cache, verifies the attestations, and makes a draft pre-release on request. Tests keep it at a draft, and its tag away from `v*`, which would publish on PyPI.
- **Licence notices in the bundles.** They held none, though the policy asked for them. `desktop_release.py` adds the npm packages, the fonts and the WebView2 loader to cargo-about's page, and the nightly compares the installed files with it.

## Checks

The tests of the CI scripts (64, 10 of them new) with Python 3.11 and 3.14; the notices from the real npm report (38 packages); the release text from the notes draft; the two workflow files as YAML (keys, pinned actions, references between jobs and steps, the syntax of the scripts). Not run: any workflow, cargo-about on the desktop app, a bundle with the notices.

**On GitHub (#566):** cargo-about accepts every crate of the desktop app. The installed app holds the notices and both licence files on Windows, macOS and Linux, and passes the smoke test and the network check. The first push failed the REUSE check: the text of BSD-3-Clause was missing in `LICENSES/`.

**With the version 0.4.0** (Windows, branch `release-v040`): 1,581 tests of the 13 crates that read or show the version and of `xtask` passed, 6 skipped; codegen changes no file; the replication gallery's 129 files match; `cargo xtask citation` passes, and its command for the release day changes only the date. Not run there: the desktop host and the Python module.

## The release

- **Merged:** #565, #566 (the workflow and the notices) and #567 (the version), whose commit 1de1ff1a is the release commit.
- **Built:** a rehearsal on the branch of #567 (run 52291849858) and the draft from `main` (run 52325106058). Both passed on three systems. The draft had the four expected files.
- **Tried:** the coordinator checked the draft's files. The owner installed the Windows file from their own terminal and tried the app; the installed app's smoke test passed.
- **Published by the owner** on 2026-12-28, 16:54:54 UTC, as a pre-release under `desktop-v0.4.0`. Afterwards: no workflow ran on the tag, PyPI has 0.1.0a0 and crates.io 0.1.0-alpha as before, all four files can be downloaded, and Zenodo gave the DOI [10.5281/zenodo.25723924](https://doi.org/10.5281/zenodo.25723924).
- **Still true:** nobody has used the app on a Mac, and no person has walked through it with a screen reader.

## Next steps

- [ ] The Linux file: how to pass on the libraries that it holds ([plan](../releases/v0.4.0-plan.md#linux)).
- [ ] The next release of the crates and the Python package takes a higher number than 0.4.0.
- [ ] After v0.4.0: a view of the licences and the version in the app, and notices in the Python wheels.
