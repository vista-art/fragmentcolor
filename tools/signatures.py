#!/usr/bin/env python3
# fc: Compares every binding's signatures with the last release tag

"""Hold the public signatures of every binding to the last release.

`build.rs` writes `generated/signatures.txt` in a repository checkout, one line per
public type or member of the web, Python, Swift and Kotlin bindings, sorted. This tool
compares that file with its copy at the newest `vX.Y.Z` tag no newer than `Cargo.toml`.

While `Cargo.toml` keeps the tag's major and minor version, the next release is a patch,
and a line the tag has that the checkout lacks fails the check: it was removed or changed.
New lines pass. A new minor or major version may change any line, so the tool lists them.
A tag that has no `generated/signatures.txt` yet passes with a notice.

Usage:
    ./fc signatures           compare with the last release tag
    ./fc signatures v0.12.8   compare with the given tag
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILE = "generated/signatures.txt"
RELEASE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")
ANNOTATE = os.environ.get("GITHUB_ACTIONS") == "true"


def git(*args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)


def read_version() -> tuple[int, int, int]:
    """The version in the `[package]` table of `Cargo.toml`."""
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    package = text.split("[package]", 1)[-1]
    match = re.search(r'^version\s*=\s*"(\d+)\.(\d+)\.(\d+)', package, re.MULTILINE)
    if match is None:
        sys.exit("signatures: Cargo.toml has no version in its [package] table")
    major, minor, patch = (int(part) for part in match.groups())
    return major, minor, patch


def read_release(tag: str) -> tuple[int, int, int] | None:
    match = RELEASE.match(tag)
    if match is None:
        return None
    major, minor, patch = (int(part) for part in match.groups())
    return major, minor, patch


def find_release(version: tuple[int, int, int]) -> str | None:
    """The newest `vX.Y.Z` tag that isn't newer than `version`."""
    releases = []
    for tag in git("tag", "--list", "v*").stdout.split():
        release = read_release(tag)
        if release is not None and release <= version:
            releases.append((release, tag))
    return max(releases)[1] if releases else None


def read_lines(text: str) -> set[str]:
    return {line.rstrip() for line in text.splitlines() if line.strip() and not line.startswith("#")}


def read_key(line: str) -> str:
    """The binding and the name a line declares, such as `swift Renderer.render`."""
    return " ".join(line.split(" ", 2)[:2])


def notice(message: str) -> None:
    print(f"::notice file={FILE}::{message}" if ANNOTATE else message)


def fail(title: str, message: str) -> None:
    print(f"::error file={FILE},title={title}::{message}" if ANNOTATE else f"{title}: {message}")


def main(args: list[str]) -> int:
    if len(args) > 1 or args[:1] in (["-h"], ["--help"]):
        print(__doc__)
        return 0 if args[:1] in (["-h"], ["--help"]) else 2

    version = read_version()
    shown = ".".join(str(part) for part in version)
    tag = args[0] if args else find_release(version)
    if tag is None:
        notice(f"No vX.Y.Z tag at or below {shown}, so there is nothing to compare with.")
        return 0
    if git("rev-parse", "--verify", "--quiet", f"{tag}^{{commit}}").returncode != 0:
        fail("Unknown tag", f"{tag} names no commit. Fetch the tags (git fetch --tags) and try again.")
        return 1
    released = git("show", f"{tag}:{FILE}")
    if released.returncode != 0:
        notice(f"{tag} has no {FILE}, so there is nothing to compare with.")
        return 0
    current = ROOT / FILE
    if not current.exists():
        fail("Missing file", f"{FILE} is missing. A cargo build in a checkout writes it.")
        return 1

    before = read_lines(released.stdout)
    after = read_lines(current.read_text(encoding="utf-8"))
    added = sorted(after - before)
    added_keys = {read_key(line) for line in added}
    removed = sorted(before - after)
    changed = [line for line in removed if read_key(line) in added_keys]
    dropped = [line for line in removed if read_key(line) not in added_keys]
    release = read_release(tag)
    patch = release is None or release[:2] == version[:2]

    print(f"Signatures against {tag}: {len(added)} added, {len(changed)} changed, {len(dropped)} removed.")
    for line in added:
        print(f"  added:   {line}")
    if not removed:
        return 0
    for line in dropped:
        print(f"  removed: {line}")
    for line in changed:
        print(f"  changed: {line}")
        for new in (a for a in added if read_key(a) == read_key(line)):
            print(f"      now: {new}")
    if not patch:
        print(f"{shown} is a new minor or major version after {tag}, so it may change signatures.")
        return 0

    for line in dropped:
        fail("Signature removed", line)
    for line in changed:
        fail("Signature changed", line)
    print(
        f"\n{shown} keeps the major and minor version of {tag}, so it may add signatures but not "
        "remove or change one. Restore the lines above, or bump the minor version "
        "(./fc bump_version m)."
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
