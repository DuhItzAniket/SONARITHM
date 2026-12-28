# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Tests of desktop_release.py; run by the `ci / changes` job with the other script tests."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

import desktop_release
from desktop_release import Problem, notes, notices, npm_texts

ROOT = desktop_release.repo_root()
RUST = "<main>\n<pre>MIT of a crate</pre>\n</main>\n"


class Notices(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def package(self, name: str, licence: str, **files: str) -> dict:
        path = self.folder / name
        path.mkdir()
        for file, text in files.items():
            (path / file.replace("_", ".")).write_text(text, encoding="utf-8")
        return {
            licence: [
                {"name": name, "versions": ["1.0"], "license": licence, "paths": [str(path)]}
            ]
        }

    def test_the_page_holds_every_text(self):
        page = notices(RUST, self.package("a", "MIT", LICENSE="(c) <A> & co"), ROOT)
        for text in (
            "MIT of a crate",
            "<h3>a 1.0</h3>",
            "(c) &lt;A&gt; &amp; co",
            "SIL OPEN FONT LICENSE",
            "Microsoft Corporation",
        ):
            self.assertIn(text, page)
        self.assertTrue(page.endswith("</section>\n</main>\n"))

    def test_a_package_without_a_text_fails(self):
        report = self.package("a", "MIT", LICENSE_spdx="MIT", README_md="MIT")
        with self.assertRaisesRegex(Problem, r"a \(MIT\) has no licence text"):
            npm_texts(report, ROOT)

    def test_apache_has_one_text_for_all(self):
        report = self.package("a", "MIT OR Apache-2.0")
        report["MIT OR Apache-2.0"][0]["author"] = "Somebody"
        ((licence, text),) = npm_texts(report, ROOT).values()
        self.assertEqual(licence, "MIT OR Apache-2.0")
        self.assertTrue(text.startswith("By Somebody\n\n"))
        self.assertIn("Apache License", text)

    def test_a_package_of_another_ones_repository(self):
        report = self.package("react", "MIT", LICENSE="(c) React")
        report["MIT"] += self.package("client-only", "MIT")["MIT"]
        self.assertEqual(npm_texts(report, ROOT)["client-only 1.0"], ("MIT", "(c) React"))

    def test_other_pages_and_empty_reports_fail(self):
        for page, report in (("<main></main>", {"MIT": []}), (RUST, {})):
            with self.assertRaises(Problem):
                notices(page, report, ROOT)


class Notes(unittest.TestCase):
    def test_the_text_after_the_line_with_addresses(self):
        text = "# Draft\n\n[x](y.md)\n\n---\n\n[a](../b.md#c) [d](https://e.f) [g](#h)\n"
        self.assertEqual(
            notes(text, "docs/x/n.md", "abc"),
            f"[a]({desktop_release.REPOSITORY}/blob/abc/docs/b.md#c) [d](https://e.f) [g](#h)\n",
        )

    def test_what_cannot_be_a_release_text_fails(self):
        for text in ("no line", "a\n---\n \n", "a\n---\n[x](../../../y.md)\n"):
            with self.assertRaises(Problem):
                notes(text, "docs/x/n.md", "abc")

    def test_the_notes_in_the_repository(self):
        for file in (ROOT / "docs/sdlc/releases").glob("v*-notes.md"):
            name = file.relative_to(ROOT).as_posix()
            body = notes(file.read_text(encoding="utf-8"), name, "abc")
            self.assertNotIn("](..", body)
            # GitHub takes at most 125,000 characters.
            self.assertLess(len(body), 100_000)


class Bundles(unittest.TestCase):
    def test_the_bundles_hold_the_notices_and_our_licences(self):
        config = json.loads(
            (ROOT / "apps/desktop/src-tauri/tauri.nightly.conf.json").read_text(encoding="utf-8")
        )
        self.assertEqual(
            sorted(config["bundle"]["resources"].values()),
            ["LICENSE-APACHE", "LICENSE-MIT", "THIRD-PARTY-NOTICES.html"],
        )

    def test_a_draft_is_all_that_the_release_makes(self):
        workflow = (ROOT / ".github/workflows/release-desktop.yml").read_text(encoding="utf-8")
        self.assertEqual(workflow.count("gh release create"), 1)
        self.assertIn("--draft --prerelease", workflow)
        self.assertNotIn("gh release edit", workflow)
        self.assertRegex(workflow, r"(?m)^on:\n  workflow_dispatch:\n")
        self.assertNotRegex(workflow, r"(?m)^  (push|pull_request|schedule|release):")
        # `v*` would start wheels.yml, which publishes on PyPI, and release-binaries.yml.
        self.assertIn('tag="desktop-v$version"', workflow)


if __name__ == "__main__":
    unittest.main()
