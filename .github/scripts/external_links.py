# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Checks each external link of the documentation once (docs/engineering/ci-cd.md).

    lychee --dump … --output links.txt './**/*.md'
    python3 .github/scripts/external_links.py links.txt --deadline 480 --summary summary.md

lychee remembers a link that answered, but not one that timed out. It asks a site that does
not answer again for every place that cites it, one after another, with every retry: a link
cited 50 times on a site that is down takes over half an hour. So this script gives lychee
each address once, and finds the places that cite a failing one itself.

A site that answers 429 (too many requests) also slows lychee down, up to 30 seconds per
request, without failing. After ``--deadline`` seconds lychee is stopped, and the report
names the sites that had not answered.

``lychee.toml`` holds the policy: exclusions, accepted codes, timeout and retries. Exits 1
when a link fails or has no answer, 2 when lychee itself did not work. Standard library
only (Python 3.11 or later, for tomllib).
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tempfile
import tomllib
from collections import Counter
from pathlib import Path
from urllib.parse import urlsplit

CONFIG = "lychee.toml"

#: A result as ``lychee -vv --mode plain`` writes it: ``[404] https://… (at 5:1) | reason``.
_RESULT = re.compile(r"^\[([^\]]+)\] (https?://\S+)(?: \(at \d+:\d+\))?(?: \| (.*))?$")

#: What ``lychee -vv`` writes when a site answers 429.
_LIMITED = re.compile(r"Host (\S+) hit rate limit \(429\)")


def unique(dump: str) -> list[str]:
    """The addresses of ``lychee --dump``, each once, without their fragments."""
    lines = (line.split() for line in dump.splitlines())
    found = {words[0].partition("#")[0] for words in lines if words}
    return sorted(link for link in found if link.startswith(("http://", "https://")))


def accepted(selectors: list[str]) -> set[int]:
    """The status codes of lychee.toml's ``accept``: ``"429"`` or ``"200..=299"``."""
    codes: set[int] = set()
    for selector in selectors:
        first, _, last = selector.partition("..=")
        codes.update(range(int(first), int(last or first) + 1))
    return codes


class Outcome:
    """What lychee said about each link."""

    def __init__(self, links: list[str], log: str, codes: set[int]) -> None:
        self.failed: dict[str, str] = {}
        self.limited: Counter[str] = Counter()
        answered: set[str] = set()
        for line in log.splitlines():
            if result := _RESULT.match(line.strip()):
                code, link, reason = result.groups()
                answered.add(link)
                if not (code.isdecimal() and int(code) in codes):
                    self.failed[link] = f"{code}: {reason}" if reason else code
            elif limited := _LIMITED.search(line):
                self.limited[limited[1]] += 1
        self.unanswered = [link for link in links if link not in answered]


def places(link: str, texts: dict[str, str]) -> list[str]:
    """Where the documents cite ``link``, as ``path:line``; not longer links that start so."""
    pattern = re.compile(re.escape(link) + r"(?![\w/%~+-]|[.?=&:,;][\w/%])")
    return [
        f"{path}:{number}"
        for path, text in texts.items()
        if link in text
        for number, line in enumerate(text.splitlines(), 1)
        if pattern.search(line)
    ]


def report(links: list[str], outcome: Outcome, texts: dict[str, str], stopped: int | None) -> str:
    """The result in Markdown, for the log and the job summary."""
    out = [
        "# External links",
        "",
        f"{len(links)} links checked once each: {len(outcome.failed)} failed, "
        f"{len(outcome.unanswered)} without an answer.",
    ]
    if stopped is not None:
        out += ["", f"lychee was stopped after {stopped} seconds."]
    if outcome.unanswered:
        out += ["", "## Sites that had not answered", ""]
        sites = Counter(urlsplit(link).hostname or link for link in outcome.unanswered)
        ordered = sorted(sites.items(), key=lambda item: (-item[1], item[0]))
        out += [f"- {site}: {count}" for site, count in ordered]
    if outcome.limited:
        out += ["", "## Sites that asked for fewer requests (429)", ""]
        out += [f"- {site}: {count}" for site, count in sorted(outcome.limited.items())]
    if outcome.failed:
        out += ["", "## Links that failed", ""]
        for link, reason in sorted(outcome.failed.items()):
            out.append(f"- <{link}>: {reason}")
            out += [f"  - {place}" for place in places(link, texts)]
    return "\n".join(out) + "\n"


def documents() -> dict[str, str]:
    """The tracked Markdown files."""
    listed = subprocess.run(
        ["git", "ls-files", "-z", "*.md"], capture_output=True, check=True, encoding="utf-8"
    ).stdout
    paths = (Path(name) for name in listed.split("\0") if name)
    return {p.as_posix(): p.read_text(encoding="utf-8") for p in paths if p.is_file()}


def check(links: list[str], deadline: int) -> tuple[str, int | None]:
    """Runs lychee on the links: what it wrote, and its exit code (None: stopped)."""
    with tempfile.TemporaryDirectory() as folder:
        listed, log = Path(folder, "links.txt"), Path(folder, "lychee.log")
        listed.write_text("\n".join(links) + "\n", encoding="utf-8")
        command = ["lychee", "-vv", "--mode", "plain", "--no-progress", "--config", CONFIG]
        code: int | None = None
        with log.open("wb") as out:
            try:
                code = subprocess.run(
                    [*command, str(listed)],
                    stdout=subprocess.DEVNULL,
                    stderr=out,
                    timeout=deadline,
                    check=False,
                ).returncode
            except subprocess.TimeoutExpired:
                pass
        return log.read_text(encoding="utf-8", errors="replace"), code


def main() -> int:
    parser = argparse.ArgumentParser(description="Checks each external link once.")
    parser.add_argument("links", type=Path, help="the output of lychee --dump")
    parser.add_argument("--deadline", type=int, default=480, help="seconds until lychee is stopped")
    parser.add_argument("--summary", type=Path, help="a file to add the report to")
    args = parser.parse_args()

    links = unique(args.links.read_text(encoding="utf-8"))
    if not links:
        print("No external links in the list: is the --dump step right?", file=sys.stderr)
        return 2
    with Path(CONFIG).open("rb") as file:
        codes = accepted(tomllib.load(file)["accept"])
    print(f"Checking {len(links)} links, for {args.deadline} seconds at most.", flush=True)
    log, code = check(links, args.deadline)
    outcome = Outcome(links, log, codes)
    if code is not None and (len(outcome.unanswered) == len(links) or (code and not outcome.failed)):
        print(f"lychee did not check the links (exit code {code}):\n{log[-4000:]}", file=sys.stderr)
        return 2

    text = report(links, outcome, documents(), args.deadline if code is None else None)
    print(text)
    if args.summary:
        with args.summary.open("a", encoding="utf-8") as file:
            file.write(text)
    return 1 if outcome.failed or outcome.unanswered else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
