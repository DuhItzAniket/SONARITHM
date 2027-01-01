# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Tests of reference_docs.py, and that the pages it writes are current; run by `ci / changes`."""

from __future__ import annotations

import json
import re
import unittest

import reference_docs
from reference_docs import COMMAND, python_page, spec_page

ROOT = reference_docs.repo_root()

PACKAGE = '''"""A package. ``x`` is code.

>>> import p
>>> p.f(1,
...     2)  # doctest: +SKIP
"""
from ._core import LIMIT, Data
__all__ = ["LIMIT", "Data", "Box", "f"]
class Box:
    """A box."""
    def __init__(self, inner) -> None: ...
    @classmethod
    def of(cls, data: dict[str, int], *, deep: bool = False) -> Box:
        """Makes one."""
    @staticmethod
    def empty(size: int = 3) -> Box:
        """An empty one."""
    @property
    def size(self) -> int:
        """How many."""
    def _hidden(self): ...
def f(a: int, b: int | None = None) -> int:
    """Adds ``a``.

    And ``b``."""
def _private(): ...
'''
STUBS = '''
LIMIT: int
class Data:
    """Data."""
    def __new__(cls, data: object) -> Data: ...
    @property
    def rows(self) -> int: ...
'''


class Python(unittest.TestCase):
    PAGE = python_page(PACKAGE, STUBS)

    def test_calls_are_written_as_they_are_made(self):
        for call in (
            "f(a: int, b: int | None=None) -> int",
            "Box.of(data: dict[str, int], *, deep: bool=False) -> Box",
            "Box.empty(size: int=3) -> Box",
            "Data(data: object) -> Data",
            "Box.size: int",
        ):
            self.assertIn(f"```python\n{call}\n```", self.PAGE)

    def test_examples_are_code_and_private_names_are_left_out(self):
        self.assertIn("```python\nimport p\np.f(1,\n    2)\n```", self.PAGE)
        self.assertIn("Adds `a`.\n\nAnd `b`.", self.PAGE)
        self.assertIn("- `LIMIT` (int)", self.PAGE)
        self.assertNotRegex(self.PAGE, "_hidden|_private|inner|(?<!`)``(?!`)")

    def test_a_public_name_needs_a_docstring_and_a_place(self):
        with self.assertRaisesRegex(ValueError, "f has no docstring"):
            python_page('"""P."""\n__all__ = ["f"]\ndef f(): ...\n', STUBS)
        with self.assertRaisesRegex(ValueError, "gone is in __all__"):
            python_page('"""P."""\n__all__ = ["gone"]\n', STUBS)


class Spec(unittest.TestCase):
    SCHEMA = {
        "properties": {
            "mode": {"$ref": "#/$defs/Mode", "description": "The | mode."},
            "names": {"type": "array", "items": {"type": "string"}},
        },
        "required": ["mode"],
        "$defs": {
            "Mode": {
                "description": "Modes.",
                "oneOf": [
                    {"const": "a", "description": "First."},
                    {"type": "object", "properties": {"k": {"type": "number"}}},
                ],
            },
            "Colour": {"enum": ["red", "blue"]},
            "Either": {"anyOf": [{"type": "number"}, {"type": "string"}, {"type": "number"}]},
        },
    }

    def test_types_are_named_and_linked(self):
        page = spec_page(self.SCHEMA, "sonarithm-spec-0.9.schema.json")
        for part in (
            "property of version 0.9",
            "| `mode` | [Mode](#mode) | yes | The \\| mode. |",
            "| `names` | list of string | no |  |",
            '### Mode\n\nModes.\n\nOne of:\n\n- `"a"`: First.\n- An object with `k`: number.',
            '### Colour\n\nOne of: `"red"`, `"blue"`.',
            "### Either\n\nOne of:\n\n- number\n- string",
        ):
            self.assertIn(part, page)

    def test_every_type_of_the_schema_has_a_place(self):
        path = reference_docs.newest_schema(ROOT / "schemas")
        schema = json.loads(path.read_text(encoding="utf-8"))
        page = spec_page(schema, path.name)
        headings = re.findall(r"(?m)^### (.+)$", page)
        self.assertEqual(sorted(headings), sorted(schema["$defs"]))
        for target in re.findall(r"\]\(#([^)]+)\)", page):
            self.assertIn(target, {heading.lower() for heading in headings})


class Pages(unittest.TestCase):
    def test_the_pages_are_current(self):
        for name, content in reference_docs.pages(ROOT).items():
            with self.subTest(page=name):
                path = ROOT / name
                held = path.read_text(encoding="utf-8") if path.is_file() else ""
                self.assertTrue(held == content, f"{name} is out of date; run `{COMMAND}`")


class SiteWorkflow(unittest.TestCase):
    """docs-site.yml has a path filter, so what the site is made from must be in it."""

    WORKFLOW = (ROOT / ".github/workflows/docs-site.yml").read_text(encoding="utf-8")

    def filters(self) -> list[list[str]]:
        blocks = re.findall(r"(?m)^    paths:\n((?:      - .+\n)+)", self.WORKFLOW)
        return [re.findall(r'- "(.+)"', block) for block in blocks]

    def test_every_page_starts_the_workflow(self):
        pull_request, push = self.filters()
        self.assertEqual(pull_request, push)
        site = json.loads((ROOT / "docs/site/site.json").read_text(encoding="utf-8"))
        pages = [page["source"] for group in site["groups"] for page in group["pages"]]
        for page in [site["home"], *pages]:
            covered = any(
                page == path or (path.endswith("/**") and page.startswith(path[:-2]))
                for path in pull_request
            )
            self.assertTrue(covered, f"{page} is not under `paths` in docs-site.yml")
        for path in pull_request:
            self.assertTrue((ROOT / path.removesuffix("/**")).exists(), path)

    def test_it_publishes_nothing_and_uses_the_browsers_of_ci(self):
        self.assertNotRegex(self.WORKFLOW, "write|deploy-pages|upload-pages|secrets")
        image = re.compile(r"mcr\.microsoft\.com/playwright:\S+")
        ci = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        self.assertEqual(set(image.findall(self.WORKFLOW)), set(image.findall(ci)))


if __name__ == "__main__":
    unittest.main()
