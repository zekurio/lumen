#!/usr/bin/env python3
"""Verify that Lumen pins every Rune crate and patch to one git URL and revision.

Checks:
1. Every Rune dependency and `[patch.crates-io]` Rune entry in `Cargo.toml`
   uses the same normalized `git` URL and full `rev`.
2. Every Rune package in `Cargo.lock` resolves to that exact URL and commit.
3. When Rune's checked-out root `Cargo.toml` is present (either via
   `--rune-manifest` or under `$CARGO_HOME/git/checkouts/rune-*/`), Lumen's
   `[patch.crates-io]` matches Rune's required patch list.
4. `flake.nix` still sets `runeHash` (or `outputHashes."rune-..."`).
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import sys
import tomllib

DEP_TABLES = ("dependencies", "dev-dependencies", "build-dependencies")


def norm_url(url: str) -> str:
    url = url.strip().rstrip("/")
    return url[:-4] if url.endswith(".git") else url


def is_rune_crate(name: str) -> bool:
    return name in ("rune", "rune-ui") or name.startswith(("rune-", "rune_"))


def git_lines(manifest: dict):
    tables = [(name, manifest.get(name, {})) for name in DEP_TABLES]
    tables.append(("workspace.dependencies", manifest.get("workspace", {}).get("dependencies", {})))
    for cfg, target in manifest.get("target", {}).items():
        for name in DEP_TABLES:
            tables.append((f"target.{cfg}.{name}", target.get(name, {})))
    for source, entries in manifest.get("patch", {}).items():
        tables.append((f"patch.{source}", entries))
    for where, entries in tables:
        for key, spec in entries.items():
            if isinstance(spec, dict) and "git" in spec:
                yield where, spec.get("package", key), norm_url(spec["git"]), spec.get("rev")


def find_checked_out_rune_manifest(rev: str) -> Path | None:
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    checkouts = cargo_home / "git" / "checkouts"
    if not checkouts.is_dir():
        return None
    short_rev = rev[:7]
    for repo_dir in sorted(checkouts.glob("rune-*")):
        if not repo_dir.is_dir():
            continue
        for candidate in (repo_dir / rev / "Cargo.toml", repo_dir / short_rev / "Cargo.toml"):
            if candidate.is_file():
                return candidate
        for child in sorted(repo_dir.iterdir()):
            manifest = child / "Cargo.toml"
            if child.is_dir() and rev.startswith(child.name) and manifest.is_file():
                return manifest
    return None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--manifest", default="Cargo.toml", type=Path)
    parser.add_argument("--lock", default="Cargo.lock", type=Path)
    parser.add_argument("--flake", default="flake.nix", type=Path)
    parser.add_argument("--rune-manifest", default=None, type=Path)
    parser.add_argument(
        "--require-rune-manifest",
        action="store_true",
        help="Fail if Rune's checked-out Cargo.toml cannot be located",
    )
    args = parser.parse_args()

    problems: list[str] = []

    with args.manifest.open("rb") as f:
        app = tomllib.load(f)
    with args.lock.open("rb") as f:
        lock = tomllib.load(f)

    lines = list(git_lines(app))
    rune_urls = {url for _, name, url, _ in lines if is_rune_crate(name)}
    rune_lines = [line for line in lines if is_rune_crate(line[1]) or line[2] in rune_urls]

    if not rune_lines:
        problems.append(f"{args.manifest}: no Rune git dependency found")
    else:
        for where, name, _url, rev in rune_lines:
            if not rev:
                problems.append(f"{where}.{name}: missing `rev`")
            elif not re.fullmatch(r"[0-9a-f]{40}", rev):
                problems.append(f"{where}.{name}: `rev` must be a full 40-char commit SHA, got {rev!r}")

        pins = {(url, rev) for _, _, url, rev in rune_lines}
        if len(pins) > 1:
            problems.append("Rune git lines disagree; pin one `git` URL and one `rev`:")
            for where, name, url, rev in rune_lines:
                problems.append(f"  {where}.{name}: git = {url} rev = {rev}")

        manifest_urls = {url for url, _ in pins}
        manifest_revs = {rev for _, rev in pins if rev}

        # Check Cargo.lock resolves every Rune git package to the same URL and commit.
        sources: dict[tuple[str, str], list[str]] = {}
        for pkg in lock.get("package", []):
            source = pkg.get("source", "")
            if not source.startswith("git+"):
                continue
            url_part, _, commit = source[4:].partition("#")
            url = norm_url(url_part.split("?", 1)[0])
            if url in manifest_urls or is_rune_crate(pkg["name"]):
                sources.setdefault((url, commit), []).append(pkg["name"])

        if not sources:
            problems.append(f"{args.lock}: no Rune git packages found")
        elif len(sources) > 1:
            problems.append(f"{args.lock}: Rune resolves to multiple commits or URLs:")
            for (url, commit), names in sorted(sources.items()):
                problems.append(f"  {url}#{commit}: {', '.join(sorted(names))}")

        for url, commit in sorted(sources):
            if url not in manifest_urls:
                problems.append(f"{args.lock}: Rune locked from {url}, expected {sorted(manifest_urls)}")
            if manifest_revs and not any(commit.startswith(rev) for rev in manifest_revs):
                problems.append(f"{args.lock}: Rune locked at {commit}, expected {sorted(manifest_revs)}")

        # Check Rune's required `[patch.crates-io]` list when the checkout is available.
        rune_manifest_path = args.rune_manifest
        if rune_manifest_path is None and len(manifest_revs) == 1:
            rune_manifest_path = find_checked_out_rune_manifest(next(iter(manifest_revs)))

        if rune_manifest_path is None and args.require_rune_manifest:
            problems.append("Rune checkout Cargo.toml not found; run `cargo fetch --locked` first")
        elif rune_manifest_path is not None:
            with rune_manifest_path.open("rb") as f:
                rune_manifest = tomllib.load(f)
            wanted = {
                spec.get("package", key) if isinstance(spec, dict) else key
                for key, spec in rune_manifest.get("patch", {}).get("crates-io", {}).items()
            }
            patched = {
                spec.get("package", key)
                for key, spec in app.get("patch", {}).get("crates-io", {}).items()
                if isinstance(spec, dict) and "git" in spec and norm_url(spec["git"]) in manifest_urls
            }
            for missing in sorted(wanted - patched):
                problems.append(f"patch.crates-io.{missing}: missing; Rune patches it at this rev")
            for extra in sorted(patched - wanted):
                problems.append(f"patch.crates-io.{extra}: Rune no longer patches it at this rev")

    if args.flake.is_file():
        flake_text = args.flake.read_text(encoding="utf-8")
        has_rune_hash = re.search(r'runeHash\s*=\s*"sha256-[A-Za-z0-9+/=]+";', flake_text)
        has_legacy_hash = re.search(
            r'outputHashes\."rune-[^"]+"\s*=\s*"sha256-[A-Za-z0-9+/=]+";', flake_text
        )
        if not (has_rune_hash or has_legacy_hash):
            problems.append(f"{args.flake}: missing runeHash entry for Rune")

    if problems:
        for problem in problems:
            print(problem, file=sys.stderr)
        return 1

    rev_display = next(iter({rev for _, _, _, rev in rune_lines if rev}), "unknown")
    print(f"Rune pins ok ({len(rune_lines)} manifest entries at {rev_display[:12]})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
