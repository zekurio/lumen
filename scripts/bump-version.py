#!/usr/bin/env python3
"""Set Lumen's release version in Cargo.toml and Cargo.lock."""

from __future__ import annotations

from pathlib import Path
import re
import sys

SEMVER_RE = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[1-9][0-9]*)?$")


def update_cargo_toml(path: Path, version: str) -> None:
    text = path.read_text(encoding="utf-8")
    # Replace the first `version = "..."` inside `[package]`.
    pattern = re.compile(
        r'(^\[package\]\r?\n(?:(?!^\[).*\r?\n)*?version\s*=\s*")([^"]+)(")',
        re.MULTILINE,
    )
    updated, count = pattern.subn(rf"\g<1>{version}\g<3>", text, count=1)
    if count != 1:
        raise RuntimeError(f"Could not locate [package].version in {path}")
    path.write_text(updated, encoding="utf-8")


def update_cargo_lock(path: Path, version: str) -> None:
    text = path.read_text(encoding="utf-8")
    # Match the root package block (`name = "lumen"` with no `source = ...`).
    pattern = re.compile(
        r'(\[\[package\]\]\r?\nname = "lumen"\r?\nversion = ")([^"]+)("\r?\n)(?!source = )',
        re.MULTILINE,
    )
    updated, count = pattern.subn(rf"\g<1>{version}\g<3>", text, count=1)
    if count != 1:
        raise RuntimeError(f"Could not locate root lumen package entry in {path}")
    path.write_text(updated, encoding="utf-8")


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: scripts/bump-version.py <X.Y.Z|X.Y.Z-rc.N>", file=sys.stderr)
        return 2

    version = sys.argv[1].strip()
    if not SEMVER_RE.fullmatch(version):
        print(f"invalid version {version!r}; expected X.Y.Z or X.Y.Z-rc.N", file=sys.stderr)
        return 1

    update_cargo_toml(Path("Cargo.toml"), version)
    update_cargo_lock(Path("Cargo.lock"), version)
    print(f"Updated Cargo.toml and Cargo.lock to {version}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
