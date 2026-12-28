# 2026-12-27: release builds in a reusable workflow, with SBOMs (C06-T04)

> **Date(s):** 2026-12-27. **Phase:** C06. **Author:** maintenance session, written by an AI agent, not yet reviewed.
> **Related:** [supply chain](../../engineering/supply-chain-and-licensing.md#sbom-auditable-binaries-and-provenance) · [CI/CD](../../engineering/ci-cd.md) · [release process](../../engineering/release-process.md#cli-binaries)

## Context and phase

- Releases had an SBOM inside each CLI archive and attestations at SLSA Build L2. C06-T04 asks for SBOMs of the Rust and frontend trees on the release, auditable binaries of the desktop app too, and Build L3.
- GitHub Actions are not run for this branch, so the workflows are written and checked, but have not run.

## What was done

- **`release-build.yml`**, a reusable workflow, builds and attests. `release-binaries.yml` and `wheels.yml` call it. Before, each job that published also signed what it had been given.
- **Only its `attest` job can sign.** It runs no project code and takes the files by artifact ID, because another job of the calling workflow could upload an artifact under a name it expects. Tests keep both rules.
- **The publishing jobs verify every file** with `gh attestation verify`, naming the workflow and the commit, before they upload it.
- **SBOMs as release assets:** one per CLI archive, one of the desktop host, one of the npm packages in the desktop UI. No new tool: `pnpm sbom` is part of pnpm.
- **The nightly desktop bundles are built with `cargo auditable`.** Tauri puts its runner arguments after `build`, where `cargo auditable` cannot work, so the runner is a small script (`.github/scripts/cargo-auditable-runner`, with a `.cmd` for Windows).
- **`release_files.py`** checks the files: the UI's SBOM names exactly the npm packages we ship, and every one with code in the real bundle; the binary carries its dependency tree, and its SBOM names every linked package; each wheel carries an SBOM.
- **No path of the building computer gets into an SBOM** (AGENTS.md rule 9). cargo-cyclonedx and maturin name our own crates by the path of the checkout. The names are made relative, maturin's SBOM is replaced by a cleaned one, and any SBOM with an absolute path is refused.

## Checks

On the Windows development PC: the 77 tests of the CI scripts (23 new) with Python 3.11 and 3.14; the SBOM of the desktop UI against the licence report (38 packages and our own 4) and against a real build (31 packages with code in it, all listed); the four workflow files as YAML (known keys, actions as pinned in the other workflows, every job, output, matrix and step that is referred to, the permissions the callers grant, the syntax of the scripts); the order of Tauri's runner arguments, with a runner that only prints them; the inputs of the pinned actions and the flags of the GitHub CLI, read in their sources and help.

**Put onto the work after v0.4.0 (2026-12-28).** `release-desktop.yml` and the licence notices came in between (#566). The nightly now makes the notices and builds with the auditable runner. The preview's check still names `desktop-nightly.yml` as the signer, which is right, because that workflow signs its own bundles; no job got a new permission. Three new tests hold that. In addition, with the real cargo-cyclonedx 0.5.10 on Windows: the SBOMs of the CLI for three systems, of the Python module and of the desktop host pass, hold no path or user name, and the CLI's is the same when it is written twice.

## What the first runs have to prove

The pull request's own dry run:

- [ ] GitHub starts both callers. It checks when a workflow starts that no called job asks for more permissions than its caller has. See it on a Dependabot pull request too, whose token is read-only: if `wheels.yml` does not start there, the attestation has to move into a second reusable workflow that only releases call.
- [ ] On Linux, Windows and macOS: the CLI's binary carries its tree, and its SBOM names every linked package.
- [ ] maturin puts the cleaned SBOM into the wheels (`--sbom-include`), on Linux from inside the container.
- [ ] The SBOMs of the desktop host and its UI are written and pass.
- [ ] The wheel tests run although the called workflow skipped the CLI's jobs.
- [ ] `desktop-nightly.yml` builds with the runner on all three systems, and the apps carry their trees and pass the smoke test as before.

By hand, after the merge and before the next tag:

- [ ] `release-binaries.yml` with `attest`: eight files are attested and all eight are verified. It adds entries to Sigstore's public log and uploads nothing.
- [ ] `wheels.yml` with `publish: testpypi`: four files are attested, verified and accepted by TestPyPI. The trusted publisher stays `wheels.yml`.

On the first tag:

- [ ] The eight files are on the GitHub release, and the command in the supply-chain document verifies a downloaded one.

## Next steps

- [ ] C06-T03: `release-desktop.yml` calls `release-build.yml` for the installers.
