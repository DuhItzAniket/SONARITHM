# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Checks what a release is made of (supply-chain-and-licensing.md, "SBOM, auditable binaries
and provenance"); run by release-build.yml and desktop-nightly.yml.

    release_files.py version
        Prints the version of the workspace, from Cargo.toml.
    release_files.py clean FILE
        Makes the names cargo-cyclonedx gives our own crates in FILE relative to the
        repository: they hold the path of the checkout.
    release_files.py sbom FILE --component NAME [--npm PROD_JSON] [--bundle DIR]
        FILE is a CycloneDX SBOM of NAME, without a path of the computer that wrote it (nor
        has any other SBOM read here). With --npm it names exactly the packages of `pnpm -r
        licenses list --json --prod`, and our own. With --bundle it names every package whose
        code is in the bundle, by the source maps of `vite build --sourcemap --outDir DIR`.
    release_files.py binary FILE --package NAME [--sbom SBOM]
        FILE carries the dependency tree that `cargo auditable` embeds, with NAME at its
        root. With --sbom, the SBOM names every package that is linked into the binary.
    release_files.py wheel FILE...
        Every wheel carries a CycloneDX SBOM of the Rust tree (PEP 770).

Exits 1 and says what is wrong. Standard library only; Python 3.10, as on ubuntu-22.04.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import zipfile
import zlib
from collections.abc import Iterator
from pathlib import Path
from urllib.parse import unquote

#: The section `cargo auditable` writes, by its name in ELF, PE and Mach-O files.
AUDITABLE_SECTION = b".dep-v0"

#: The scope of our own npm packages. They are in the SBOM, and not in the licence report.
OWN_NPM_SCOPE = "@sonarithm/"

#: No dependency tree is near this size; it bounds what a false match can unpack to.
MAX_TREE_BYTES = 16 * 1024 * 1024

#: An absolute path of the computer that wrote a file, with a home folder's user name or not
#: (AGENTS.md rule 9). Web addresses are taken out before the search.
ABSOLUTE_PATH = re.compile(
    r"file:/{3}[^/]|(?<![a-z])[a-z]:[\\/]|/(?:home|users|root|github)/",
    re.IGNORECASE,
)
WEB_ADDRESS = re.compile(r"(?:https?|ssh|git)://\S*", re.IGNORECASE)


class Problem(Exception):
    """A release file is not what it should be."""


def repo_root() -> Path:
    return Path(__file__).resolve().parents[2]


def workspace_version(manifest: str) -> str:
    """`version` of `[workspace.package]`, the one version of every crate."""
    section = re.search(r"(?ms)^\[workspace\.package\]$(.*?)(?=^\[|\Z)", manifest)
    version = section and re.search(r'(?m)^version = "([^"]+)"', section.group(1))
    if not version:
        raise Problem("Cargo.toml has no version in [workspace.package]")
    return version.group(1)


def full_name(component: dict) -> str:
    """An npm package's name with its scope, which CycloneDX keeps in `group`."""
    group = component.get("group")
    return f"{group}/{component['name']}" if group else component["name"]


def absolute_path(text: str) -> str | None:
    """`text` if it holds an absolute path. Package URLs encode theirs up to twice."""
    text = WEB_ADDRESS.sub("", unquote(unquote(text)))
    return text if ABSOLUTE_PATH.search(text) else None


def strings(value: object) -> Iterator[str]:
    """Every text in a JSON value."""
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for key, inner in value.items():
            yield key
            yield from strings(inner)
    elif isinstance(value, list):
        for inner in value:
            yield from strings(inner)


def cleaned(sbom: str, root: str) -> str:
    """The SBOM with `path+file:///<root>/crates/x#1.0.0` as `path+crates/x#1.0.0`."""
    return sbom.replace(f"path+{root}/", "path+")


def load_sbom(data: bytes, where: str) -> dict:
    try:
        sbom = json.loads(data)
    except ValueError as error:
        raise Problem(f"{where}: not JSON ({error})") from error
    if not isinstance(sbom, dict) or sbom.get("bomFormat") != "CycloneDX":
        raise Problem(f"{where}: not a CycloneDX SBOM")
    if not sbom.get("specVersion"):
        raise Problem(f"{where}: no specVersion")
    if "component" not in sbom.get("metadata", {}):
        raise Problem(f"{where}: does not say what it describes (metadata.component)")
    if not sbom.get("components"):
        raise Problem(f"{where}: lists no component")
    paths = [text for text in strings(sbom) if absolute_path(text)]
    if paths:
        raise Problem(f"{where}: {len(paths)} texts hold an absolute path, such as {paths[0]!r}")
    return sbom


def listed(sbom: dict) -> set[tuple[str, str]]:
    """(name, version) of everything the SBOM lists, with what it describes."""
    components = [sbom["metadata"]["component"], *sbom["components"]]
    return {(full_name(c), c.get("version", "")) for c in components}


def names(packages: set[tuple[str, str]]) -> str:
    """At most ten packages, for a message."""
    some = [f"{name}@{version}" for name, version in sorted(packages)]
    more = f" and {len(some) - 10} more" if len(some) > 10 else ""
    return ", ".join(some[:10]) + more


def bundled(folder: Path) -> set[tuple[str, str]]:
    """(name, version) of every npm package with code in a Vite build, by its source maps.

    A map names each module by its path from the map. The package is the nearest folder above
    it whose package.json has a name and a version. What Vite adds itself (a few lines that
    load the parts of the bundle) is in no map.
    """
    maps = sorted(folder.rglob("*.js.map"))
    if not maps:
        raise Problem(f"{folder.name}: no source map; build with `vite build --sourcemap`")
    found = {}
    for map_file in maps:
        for source in json.loads(map_file.read_text(encoding="utf-8")).get("sources", []):
            if not source or "node_modules/" not in source:
                continue
            place = (map_file.parent / source).resolve().parent
            if place not in found:
                found[place] = package_of(place)
    if not found:
        raise Problem(f"{folder.name}: no npm package in its source maps")
    return set(found.values())


def package_of(place: Path) -> tuple[str, str]:
    for folder in (place, *place.parents):
        if folder.name == "node_modules":
            break
        manifest = folder / "package.json"
        if manifest.is_file():
            content = json.loads(manifest.read_text(encoding="utf-8"))
            if content.get("name") and content.get("version"):
                return content["name"], content["version"]
    raise Problem(f"no package.json with a name and a version for {place.name}")


def check_sbom(
    sbom: dict,
    where: str,
    component: str,
    npm: dict | None = None,
    code: set[tuple[str, str]] | None = None,
) -> str:
    described = full_name(sbom["metadata"]["component"])
    if described != component:
        raise Problem(f"{where}: describes {described}, not {component}")
    without = {
        (full_name(c), c.get("version", "")) for c in sbom["components"] if not c.get("purl")
    }
    if without:
        raise Problem(f"{where}: no package URL for {names(without)}")
    if npm is not None:
        shipped = {
            (entry["name"], version)
            for entries in npm.values()
            for entry in entries
            for version in entry.get("versions", [])
        }
        found = {p for p in listed(sbom) if not p[0].startswith(OWN_NPM_SCOPE)}
        if shipped - found:
            raise Problem(f"{where}: shipped but not listed: {names(shipped - found)}")
        if found - shipped:
            raise Problem(f"{where}: listed but not shipped: {names(found - shipped)}")
    if code is not None and code - listed(sbom):
        raise Problem(f"{where}: in the bundle, not listed: {names(code - listed(sbom))}")
    in_bundle = f", {len(code)} of them with code in the bundle" if code is not None else ""
    count = len(sbom["components"])
    return f"{where}: CycloneDX {sbom['specVersion']}, {count} components{in_bundle}"


def dependency_tree(binary: bytes) -> dict:
    """The dependency tree in a binary built by `cargo auditable`: zlib-compressed JSON.

    The tree is found by unpacking what looks like zlib data, not by reading the section
    tables of three file formats. The section's name must be there as well, because that is
    where cargo-audit, Trivy and osv-scanner look.
    """
    if AUDITABLE_SECTION not in binary:
        raise Problem("no .dep-v0 section: not built with `cargo auditable`")
    for match in re.finditer(rb"\x78[\x01\x5e\x9c\xda]", binary):
        try:
            data = zlib.decompressobj().decompress(binary[match.start() :], MAX_TREE_BYTES)
            tree = json.loads(data)
        except (zlib.error, ValueError):
            continue
        if isinstance(tree, dict) and isinstance(tree.get("packages"), list):
            return tree
    raise Problem("a .dep-v0 section, but no dependency tree in it")


def check_binary(tree: dict, where: str, package: str, sbom: dict | None = None) -> str:
    roots = [p["name"] for p in tree["packages"] if p.get("root")]
    if roots != [package]:
        raise Problem(f"{where}: the tree's root is {', '.join(roots) or 'missing'}, not {package}")
    # Packages without a kind are linked in; build scripts and macros are `build`.
    linked = {
        (p["name"], p["version"]) for p in tree["packages"] if p.get("kind", "runtime") == "runtime"
    }
    if sbom is not None and linked - listed(sbom):
        raise Problem(f"{where}: in the binary, not in its SBOM: {names(linked - listed(sbom))}")
    return f"{where}: {package} with {len(linked)} linked packages of {len(tree['packages'])}"


def check_wheel(path: Path) -> str:
    with zipfile.ZipFile(path) as wheel:
        sboms = [n for n in wheel.namelist() if re.search(r"\.dist-info/sboms/.+\.json$", n)]
        crates = []
        for name in sboms:
            sbom = load_sbom(wheel.read(name), f"{path.name}:{name}")
            crates.append(sbom["metadata"]["component"]["name"])
    if not any(crate.startswith("sonarithm") for crate in crates):
        raise Problem(f"{path.name}: no SBOM of the Rust tree in .dist-info/sboms/")
    return f"{path.name}: SBOM of {', '.join(crates)}"


def run(argv: list[str]) -> list[str]:
    parser = argparse.ArgumentParser(description="Checks the files of a release.")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("version")
    sbom = commands.add_parser("sbom")
    sbom.add_argument("file", type=Path)
    sbom.add_argument("--component", required=True)
    sbom.add_argument("--npm", type=Path)
    sbom.add_argument("--bundle", type=Path)
    clean = commands.add_parser("clean")
    clean.add_argument("file", type=Path)
    binary = commands.add_parser("binary")
    binary.add_argument("file", type=Path)
    binary.add_argument("--package", required=True)
    binary.add_argument("--sbom", type=Path)
    wheel = commands.add_parser("wheel")
    wheel.add_argument("files", type=Path, nargs="+")
    args = parser.parse_args(argv)

    if args.command == "version":
        return [workspace_version((repo_root() / "Cargo.toml").read_text(encoding="utf-8"))]
    if args.command == "wheel":
        return [check_wheel(path) for path in args.files]
    where = args.file.name
    if args.command == "clean":
        text = args.file.read_text(encoding="utf-8")
        args.file.write_text(cleaned(text, repo_root().as_uri()), encoding="utf-8", newline="\n")
        return []
    if args.command == "sbom":
        npm = json.loads(args.npm.read_text(encoding="utf-8")) if args.npm else None
        code = bundled(args.bundle) if args.bundle else None
        content = load_sbom(args.file.read_bytes(), where)
        return [check_sbom(content, where, args.component, npm, code)]
    described = load_sbom(args.sbom.read_bytes(), args.sbom.name) if args.sbom else None
    return [check_binary(dependency_tree(args.file.read_bytes()), where, args.package, described)]


def main(argv: list[str]) -> int:
    try:
        lines = run(argv)
    except Problem as problem:
        print(f"::error title=release files::{problem}")
        return 1
    if lines:
        print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
