# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Tests of external_links.py. The log lines are as lychee 0.24.2 wrote them."""

import tomllib
import unittest
from pathlib import Path

from external_links import Outcome, accepted, places, report, unique

LOG = """\
[200] https://a.example/one (at 1:1)
[DEBUG] Host b.example hit rate limit (429), increasing backoff from 0ms to 500ms
[429] https://b.example/x (at 3:1) | 429 Too Many Requests
[DEBUG] Host b.example applying backoff delay of 500ms due to previous rate limiting or errors
[404] https://a.example/gone (at 2:1) | Rejected status code: 404 Not Found
[TIMEOUT] https://c.example/slow (at 4:1) | Request timed out
"""

LINKS = [
    "https://a.example/gone",
    "https://a.example/one",
    "https://b.example/x",
    "https://c.example/slow",
    "https://d.example/1",
    "https://d.example/2",
]


class Links(unittest.TestCase):
    def test_each_address_is_kept_once_without_its_fragment(self) -> None:
        dump = "https://a.example/x#one\nhttps://a.example/x\n\nhttp://b.example/ extra\nfile:///c\n"
        self.assertEqual(unique(dump), ["http://b.example/", "https://a.example/x"])

    def test_accept_takes_codes_and_ranges(self) -> None:
        self.assertEqual(accepted(["200..=202", "429"]), {200, 201, 202, 429})

    def test_the_policy_file_can_be_read(self) -> None:
        with (Path(__file__).resolve().parents[2] / "lychee.toml").open("rb") as file:
            codes = accepted(tomllib.load(file)["accept"])
        self.assertTrue({200, 429} <= codes)
        self.assertNotIn(404, codes)


class Results(unittest.TestCase):
    def setUp(self) -> None:
        self.outcome = Outcome(LINKS, LOG, accepted(["200..=299", "429"]))

    def test_an_accepted_code_is_no_failure(self) -> None:
        self.assertEqual(
            self.outcome.failed,
            {
                "https://a.example/gone": "404: Rejected status code: 404 Not Found",
                "https://c.example/slow": "TIMEOUT: Request timed out",
            },
        )

    def test_links_without_a_result_are_unanswered(self) -> None:
        self.assertEqual(self.outcome.unanswered, ["https://d.example/1", "https://d.example/2"])

    def test_the_report_names_the_places_and_the_sites(self) -> None:
        texts = {"docs/a.md": "x\n[gone](https://a.example/gone)\n"}
        text = report(LINKS, self.outcome, texts, 480)
        self.assertIn("6 links checked once each: 2 failed, 2 without an answer.", text)
        self.assertIn("lychee was stopped after 480 seconds.", text)
        self.assertIn("- d.example: 2\n", text)
        self.assertIn("- b.example: 1\n", text)
        self.assertIn("  - docs/a.md:2\n", text)


class Places(unittest.TestCase):
    def test_a_longer_link_is_another_link(self) -> None:
        texts = {
            "a.md": "(https://a.example/issues/1)\nhttps://a.example/issues/18\n",
            "b.md": "See https://a.example/issues/1.\n<https://a.example/issues/1#part>\n"
            "https://a.example/issues/1/more https://a.example/issues/1?x=1\n",
        }
        self.assertEqual(places("https://a.example/issues/1", texts), ["a.md:1", "b.md:1", "b.md:2"])


if __name__ == "__main__":
    unittest.main()
