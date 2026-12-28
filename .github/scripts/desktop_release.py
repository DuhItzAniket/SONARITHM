# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Texts of a desktop preview (release-process.md, "Desktop preview"); run by
desktop-nightly.yml and release-desktop.yml.

    desktop_release.py version
        Prints the version of the workspace, from Cargo.toml.
    desktop_release.py notices RUST_HTML PROD_JSON --output FILE
        The licences of what the app ships: cargo-about's page of the Rust crates, with the
        npm packages of `pnpm -r licenses list --json --prod`, the fonts and the WebView2
        loader added to it. Fails on a package whose licence text is not found.
    desktop_release.py notes FILE --commit SHA --output FILE
        The text of the GitHub release: FILE after its first `---` line, with the links to
        files of the repository made into addresses at that commit.

Exits 1 and says what is wrong. Standard library only.
"""

from __future__ import annotations

import argparse
import html
import json
import posixpath
import re
import sys
import tomllib
from pathlib import Path

REPOSITORY = "https://github.com/DuhItzAniket/SONARITHM"

#: Names of a licence text in an npm package. `LICENSE.spdx` names a licence and has no text.
LICENCE_FILE = re.compile(r"(licen[cs]e|copying|notice)([-.].*)?", re.IGNORECASE)

#: Packages without a licence text that are published from the repository of another one.
TEXT_OF = {"client-only": "react"}

#: What is in the app and in neither report: (heading, licence, file with the text).
OTHER = (
    ("IBM Plex Sans and IBM Plex Mono (fonts)", "OFL-1.1", "packages/ui/fonts/LICENSE.txt"),
    (
        "Microsoft Edge WebView2 loader (Windows only)",
        "BSD-3-Clause",
        "apps/desktop/src-tauri/notices/webview2-loader.txt",
    ),
)


class Problem(Exception):
    """A text cannot be made as it should be."""


def repo_root() -> Path:
    return Path(__file__).resolve().parents[2]


def version(root: Path) -> str:
    with (root / "Cargo.toml").open("rb") as file:
        return tomllib.load(file)["workspace"]["package"]["version"]


def package_texts(folder: Path) -> list[str]:
    files = sorted(f for f in folder.iterdir() if f.is_file() and LICENCE_FILE.fullmatch(f.name))
    return [f.read_text(encoding="utf-8").strip() for f in files if f.suffix != ".spdx"]


def npm_texts(report: dict, root: Path) -> dict[str, tuple[str, str]]:
    """`name version` of every package, with its licence and the text."""
    entries = [entry for group in report.values() for entry in group]
    by_name = {entry["name"]: entry for entry in entries}
    out = {}
    for entry in sorted(entries, key=lambda entry: (entry["name"], entry["versions"])):
        name = entry["name"]
        source = by_name.get(TEXT_OF.get(name), entry)
        texts = [text for path in source["paths"] for text in package_texts(Path(path))]
        if not texts and "Apache-2.0" in entry["license"].split():
            texts = [(root / "LICENSES" / "Apache-2.0.txt").read_text(encoding="utf-8").strip()]
            if entry.get("author"):
                texts.insert(0, f"By {entry['author']}")
        if not texts:
            raise Problem(f"{name} ({entry['license']}) has no licence text")
        label = f"{name} {', '.join(entry['versions'])}"
        out[label] = (entry["license"], "\n\n".join(dict.fromkeys(texts)))
    if not out:
        raise Problem("the npm report names no package")
    return out


def section(heading: str, licence: str, text: str) -> str:
    return (
        f"<section>\n<h3>{html.escape(heading)}</h3>\n<p>Licence: {html.escape(licence)}</p>\n"
        f"<pre>{html.escape(text)}</pre>\n</section>\n"
    )


def notices(rust: str, report: dict, root: Path) -> str:
    if rust.count("</main>") != 1 or "<pre>" not in rust:
        raise Problem("this is not the page of cargo-about")
    parts = ["<h2>Packages of the user interface</h2>\n"]
    parts += [section(name, *entry) for name, entry in npm_texts(report, root).items()]
    parts.append("<h2>Fonts and other parts</h2>\n")
    for heading, licence, file in OTHER:
        parts.append(section(heading, licence, (root / file).read_text(encoding="utf-8").strip()))
    return rust.replace("</main>", "".join(parts) + "</main>")


def notes(text: str, file: str, commit: str) -> str:
    """The release text of `file`, a path in the repository."""
    _, line, body = text.partition("\n---\n")
    if not line or not body.strip():
        raise Problem(f"{file}: no text after a `---` line")

    def address(link: re.Match[str]) -> str:
        path, mark, heading = link.group(1).partition("#")
        target = posixpath.normpath(posixpath.join(posixpath.dirname(file), path))
        if target.startswith(".."):
            raise Problem(f"{file}: a link out of the repository: {path}")
        return f"]({REPOSITORY}/blob/{commit}/{target}{mark}{heading})"

    return re.sub(r"\]\((?!https?:|mailto:|#)([^)\s]+)\)", address, body).strip() + "\n"


def run(argv: list[str]) -> str | None:
    parser = argparse.ArgumentParser(description="Texts of a desktop preview.")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("version")
    licences = commands.add_parser("notices")
    licences.add_argument("rust", type=Path)
    licences.add_argument("npm", type=Path)
    licences.add_argument("--output", type=Path, required=True)
    release = commands.add_parser("notes")
    release.add_argument("file")
    release.add_argument("--commit", required=True)
    release.add_argument("--output", type=Path, required=True)
    args = parser.parse_args(argv)
    root = repo_root()
    if args.command == "version":
        return version(root)
    if args.command == "notices":
        report = json.loads(args.npm.read_text(encoding="utf-8"))
        text = notices(args.rust.read_text(encoding="utf-8"), report, root)
    else:
        text = notes((root / args.file).read_text(encoding="utf-8"), args.file, args.commit)
    args.output.write_text(text, encoding="utf-8", newline="\n")
    return None


def main(argv: list[str]) -> int:
    try:
        line = run(argv)
    except Problem as problem:
        print(f"::error title=desktop release::{problem}")
        return 1
    if line:
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
