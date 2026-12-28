# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Tests of release_files.py and of the release workflows' rules; run by `ci / changes`."""

from __future__ import annotations

import io
import json
import re
import tempfile
import unittest
import zipfile
import zlib
from contextlib import redirect_stdout
from pathlib import Path

import release_files
from release_files import (
    Problem,
    absolute_path,
    bundled,
    check_binary,
    check_sbom,
    check_wheel,
    cleaned,
    dependency_tree,
    load_sbom,
    workspace_version,
)

ROOT = release_files.repo_root()
WORKFLOWS = ROOT / ".github" / "workflows"


def sbom(name: str, *components: dict, group: str | None = None) -> dict:
    described = {"name": name, "version": "1.0.0"}
    if group:
        described["group"] = group
    return {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "metadata": {"component": described},
        "components": list(components),
    }


def part(name: str, version: str = "1.0.0", group: str | None = None) -> dict:
    out = {"name": name, "version": version, "purl": f"pkg:x/{name}@{version}"}
    if group:
        out["group"] = group
    return out


def tree(*packages: tuple[str, str, str]) -> dict:
    """A cargo-auditable tree: `app` at the root, then (name, version, kind)."""
    out = [{"name": "app", "version": "1.0.0", "source": "local", "root": True}]
    for name, version, kind in packages:
        out.append({"name": name, "version": version, "source": "crates.io"})
        if kind != "runtime":
            out[-1]["kind"] = kind
    return {"packages": out}


def built(content: dict) -> bytes:
    """What a binary with an embedded tree looks like, after data that only looks like zlib."""
    fake = b"\x78\x9c\xff\xff" + zlib.compress(b"[1, 2]") + zlib.compress(b"no json")
    return b"MZ" + fake + b".dep-v0\0" + zlib.compress(json.dumps(content).encode()) + b"\0" * 64


class Version(unittest.TestCase):
    def test_is_the_workspace_version_and_no_other(self):
        manifest = '[package]\nversion = "9.9.9"\n\n[workspace.package]\nversion = "0.4.0"\n'
        self.assertEqual(workspace_version(manifest + '[x]\nversion = "8.8.8"\n'), "0.4.0")

    def test_a_manifest_without_one_is_a_problem(self):
        with self.assertRaises(Problem):
            workspace_version('[workspace.package]\nedition = "2024"\n[x]\nversion = "1.0.0"\n')

    def test_of_this_repository(self):
        manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
        self.assertRegex(workspace_version(manifest), r"^\d+\.\d+\.\d+")


class Sbom(unittest.TestCase):
    NPM = {"MIT": [{"name": "react", "versions": ["19.0.0"]}, {"name": "@x/y", "versions": ["2.0.0"]}]}

    def ui(self, *extra: dict) -> dict:
        own = part("ui", group="@sonarithm")
        return sbom("desktop", part("react", "19.0.0"), own, *extra, group="@sonarithm")

    def check(self, content: dict) -> str:
        return check_sbom(content, "ui.json", "@sonarithm/desktop", self.NPM)

    def test_the_shipped_packages_and_our_own(self):
        self.assertIn("3 components", self.check(self.ui(part("y", "2.0.0", "@x"))))

    def test_a_missing_and_an_additional_package_are_problems(self):
        with self.assertRaisesRegex(Problem, "shipped but not listed: @x/y@2.0.0"):
            self.check(self.ui())
        with self.assertRaisesRegex(Problem, "listed but not shipped: left-pad@1.0.0"):
            self.check(self.ui(part("y", "2.0.0", "@x"), part("left-pad")))

    def test_another_version_is_a_problem(self):
        with self.assertRaisesRegex(Problem, "@x/y@2.0.0"):
            self.check(self.ui(part("y", "2.0.1", "@x")))

    def test_the_component_and_the_package_urls_are_checked(self):
        with self.assertRaisesRegex(Problem, "describes a, not b"):
            check_sbom(sbom("a", part("c")), "a.json", "b")
        with self.assertRaisesRegex(Problem, "no package URL for c@1"):
            check_sbom(sbom("a", {"name": "c", "version": "1"}), "a.json", "a")

    def test_what_is_not_an_sbom_is_a_problem(self):
        no_component = {"bomFormat": "CycloneDX", "specVersion": "1.5", "components": [part("c")]}
        for content in (b"", b"[]", b"{}", json.dumps(sbom("a")), json.dumps(no_component)):
            with self.subTest(content=content), self.assertRaises(Problem):
                load_sbom(content, "a.json")


class Paths(unittest.TestCase):
    """No SBOM holds a path of the computer that wrote it (AGENTS.md rule 9)."""

    def test_absolute_paths_are_found_also_when_encoded(self):
        for text in (
            "path+file:///home/someone/sonarithm/crates/x#1.0.0",
            "path+file:///D:/a/sonarithm/crates/x#1.0.0",
            "C:\\Users\\someone\\x",
            "built in /Users/someone/x",
            "pkg:cargo/x@1.0.0?download_url=file:%2F%2F%2Fsrv%2Fx",
            "pkg:cargo/x@1.0.0?download_url=file%253A%252F%252F%252Fsrv%252Fx",
        ):
            with self.subTest(text=text):
                self.assertTrue(absolute_path(text))

    def test_what_is_no_absolute_path_is_left_alone(self):
        for text in (
            "path+crates/x#1.0.0",
            "pkg:cargo/x@1.0.0?download_url=file:%2F%2F..%2Fx",
            "https://example.org/home/x and http://localhost/users/",
            "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.0",
            "Option a:\nthe first",
            "urn:uuid:3efb9faa-eb46-42bd-b878-4e5e72676cb3",
        ):
            with self.subTest(text=text):
                self.assertIsNone(absolute_path(text))

    def test_our_crates_get_names_relative_to_the_repository(self):
        root = "file:///home/someone/sonarithm"
        described = part("x") | {"bom-ref": f"path+{root}/crates/x#1.0.0"}
        text = json.dumps(sbom("app", described))
        with self.assertRaisesRegex(Problem, "1 texts hold an absolute path"):
            load_sbom(text.encode(), "a.json")
        clean = cleaned(text, root)
        load_sbom(clean.encode(), "a.json")
        self.assertIn('"path+crates/x#1.0.0"', clean)


class Bundle(unittest.TestCase):
    def build(self, *sources: str) -> Path:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name).resolve()
        react = root / "node_modules" / ".pnpm" / "react@19.0.0" / "node_modules" / "react"
        (react / "cjs").mkdir(parents=True)
        (react / "package.json").write_text('{"name": "react", "version": "19.0.0"}')
        # A folder that only says how its modules are read is not the package.
        (react / "cjs" / "package.json").write_text('{"type": "commonjs"}')
        (root / "dist").mkdir()
        (root / "dist" / "a.js.map").write_text(json.dumps({"sources": list(sources)}))
        return root / "dist"

    REACT = "../node_modules/.pnpm/react@19.0.0/node_modules/react/cjs/react.js"

    def test_the_packages_with_code_in_the_bundle_are_listed(self):
        code = bundled(self.build("../src/main.tsx", self.REACT))
        self.assertEqual(code, {("react", "19.0.0")})
        text = check_sbom(sbom("ui", part("react", "19.0.0")), "ui.json", "ui", code=code)
        self.assertIn("1 of them with code in the bundle", text)
        with self.assertRaisesRegex(Problem, "in the bundle, not listed: react@19.0.0"):
            check_sbom(sbom("ui", part("react", "18.0.0")), "ui.json", "ui", code=code)

    def test_a_build_that_shows_nothing_is_a_problem(self):
        for sources in ((), ("../src/main.tsx",), ("../node_modules/gone/index.js",)):
            with self.subTest(sources=sources), self.assertRaises(Problem):
                bundled(self.build(*sources))
        with tempfile.TemporaryDirectory() as empty, self.assertRaisesRegex(Problem, "source map"):
            bundled(Path(empty))


class Binary(unittest.TestCase):
    def test_the_tree_is_found_among_data_that_looks_like_it(self):
        content = tree(("serde", "1.0.0", "runtime"))
        self.assertEqual(dependency_tree(built(content)), content)

    def test_a_binary_without_a_tree_is_a_problem(self):
        with self.assertRaisesRegex(Problem, "cargo auditable"):
            dependency_tree(b"MZ" + zlib.compress(json.dumps(tree()).encode()))
        with self.assertRaisesRegex(Problem, "no dependency tree"):
            dependency_tree(b"MZ.dep-v0\0" + zlib.compress(b"{}"))

    def test_every_linked_package_is_in_the_sbom(self):
        content = tree(("serde", "1.0.0", "runtime"), ("cc", "1.2.0", "build"))
        self.assertIn("2 linked packages of 3", check_binary(content, "app", "app"))
        check_binary(content, "app", "app", sbom("app", part("serde")))
        with self.assertRaisesRegex(Problem, "not in its SBOM: serde@1.0.0"):
            check_binary(content, "app", "app", sbom("app", part("serde", "1.0.1")))

    def test_the_root_is_the_package(self):
        with self.assertRaisesRegex(Problem, "root is app, not other"):
            check_binary(tree(), "app", "other")
        with self.assertRaisesRegex(Problem, "root is missing"):
            check_binary({"packages": []}, "app", "app")


class Wheel(unittest.TestCase):
    def wheel(self, files: dict[str, str]) -> Path:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        path = Path(folder.name) / "sonarithm-1.0.0-cp310-abi3-any.whl"
        with zipfile.ZipFile(path, "w") as archive:
            for name, text in files.items():
                archive.writestr(name, text)
        return path

    def test_the_sbom_of_the_rust_tree_is_needed(self):
        folder = "sonarithm-1.0.0.dist-info/sboms/"
        ours = json.dumps(sbom("sonarithm-python", part("serde")))
        libraries = json.dumps(sbom("auditwheel", part("alsa-lib")))
        both = {folder + "a.cyclonedx.json": ours, folder + "auditwheel.cdx.json": libraries}
        self.assertIn("sonarithm-python", check_wheel(self.wheel(both)))
        for files in ({}, {"sboms/a.json": ours}, {folder + "auditwheel.cdx.json": libraries}):
            with self.subTest(files=list(files)), self.assertRaises(Problem):
                check_wheel(self.wheel(files))

    def test_a_problem_is_an_error_of_the_job(self):
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(release_files.main(["wheel", str(self.wheel({}))]), 1)
        self.assertTrue(out.getvalue().startswith("::error title=release files::"))


def jobs(name: str) -> dict[str, str]:
    """The text of each job of a workflow, without comment lines."""
    text = (WORKFLOWS / name).read_text(encoding="utf-8")
    text = re.sub(r"(?m)^\s*#.*\n", "", text)
    parts = re.split(r"(?m)^  ([\w-]+):\n", text.split("\njobs:\n", 1)[1])
    return dict(zip(parts[1::2], parts[2::2], strict=True))


class ReleaseWorkflows(unittest.TestCase):
    """What SLSA Build L3 needs, kept while the workflows change (C06-T04)."""

    SIGNING = "id-token: write"

    def test_only_the_attest_job_can_sign_and_it_runs_no_project_code(self):
        build = jobs("release-build.yml")
        self.assertEqual([n for n, job in build.items() if self.SIGNING in job], ["attest"])
        self.assertEqual([n for n, job in build.items() if "attestations: write" in job], ["attest"])
        for code in ("actions/checkout", ".github/scripts", "cargo", "pnpm", "cache"):
            self.assertNotIn(code, build["attest"])

    def test_the_attest_job_takes_the_files_by_id_from_every_build_job(self):
        build = jobs("release-build.yml")
        attest = build.pop("attest")
        self.assertNotRegex(attest, r"(?m)^\s+(name|pattern): ")
        for name, job in build.items():
            outputs = re.search(r"(?m)^    outputs:\n((?:      .*\n)+)", job)
            self.assertIsNotNone(outputs, name)
            for output in re.findall(r"(?m)^      (\w+):", outputs.group(1)):
                self.assertIn(f"needs.{name}.outputs.{output} ", attest)

    def test_the_callers_verify_the_files_they_publish(self):
        for name in ("release-binaries.yml", "wheels.yml"):
            with self.subTest(workflow=name):
                caller = jobs(name)
                self.assertIn("uses: ./.github/workflows/release-build.yml", caller["build"])
                publish = caller["publish"]
                self.assertIn('/.github/workflows/release-build.yml" --source-digest', publish)
                verified = publish.index("gh attestation verify")
                for upload in re.finditer("gh release upload|gh-action-pypi-publish", publish):
                    self.assertLess(verified, upload.start())
                for job in caller.values():
                    self.assertNotIn("attest-build-provenance", job)

    def test_the_desktop_preview_verifies_the_workflow_that_signs_its_bundles(self):
        calls = jobs("release-desktop.yml")
        signer = re.search(r"uses: \./(\.github/workflows/([\w-]+\.yml))", calls["build"])
        self.assertIn("attest-build-provenance", "".join(jobs(signer.group(2)).values()))
        for name, job in calls.items():
            self.assertNotIn("attest-build-provenance", job, name)
        self.assertIn(f'--signer-workflow "$GITHUB_REPOSITORY/{signer.group(1)}"', calls["files"])

    def test_the_desktop_workflows_have_the_permissions_they_need_and_no_more(self):
        sign = ["contents: read", "id-token: write", "attestations: write"]
        needed = {
            "desktop-nightly.yml": {"desktop-nightly": sign},
            "release-desktop.yml": {
                "build": sign,
                "files": ["contents: read", "attestations: read"],
                "draft": ["contents: write"],
            },
        }
        for workflow, expected in needed.items():
            found = {
                name: re.findall(r"(?m)^      (\S+: \S+)$", re.search(
                    r"(?m)^    permissions:\n((?:      \S.*\n)+)", job).group(1))
                for name, job in jobs(workflow).items()
            }
            self.assertEqual(found, expected)

    def test_a_release_build_of_the_desktop_app_restores_no_cache(self):
        (job,) = jobs("desktop-nightly.yml").values()
        self.assertRegex(job, r"rust-cache@.*\n\s+if: \$\{\{ !inputs\.release \}\}\n")
        self.assertIn("cache: ${{ !inputs.release && 'pnpm' || '' }}", job)

    def test_no_cache_is_restored(self):
        for name in ("release-build.yml", "release-binaries.yml", "wheels.yml"):
            for job in jobs(name).values():
                self.assertNotRegex(job, r"rust-cache|actions/cache|cache: (?!false)")


if __name__ == "__main__":
    unittest.main()
