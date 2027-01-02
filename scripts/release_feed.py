#!/usr/bin/env python3
"""Build one update feed from GitHub release assets and verified SHA256SUMS.txt."""

import json
from pathlib import Path
import re
import sys

from release_version import Version


INSTALLERS = {
    "windows-x86_64": "x86_64-windows-setup.exe",
    "linux-x86_64-appimage": "x86_64.AppImage",
    "macos-aarch64": "aarch64-macos.zip",
}


def manifest(version, commit, release, checksums):
    if not re.fullmatch("[0-9a-f]{40}", commit):
        raise ValueError("Missing release commit SHA")
    if release["draft"] or release["tag_name"] != version.tag:
        raise ValueError(f"Expected a published release for {version.tag}")
    if release["prerelease"] != (version.channel != "stable"):
        raise ValueError("Release channel and GitHub prerelease flag disagree")
    if not release["published_at"] or not release["published_at"].endswith("Z"):
        raise ValueError("Missing UTC publication time")
    assets = {asset["name"]: asset for asset in release["assets"]}
    platforms = {}
    for platform, suffix in INSTALLERS.items():
        name = f"lumen-{version.tag}-{suffix}"
        asset = assets[name]
        url = f"https://github.com/zekurio/lumen/releases/download/{version.tag}/{name}"
        if asset["browser_download_url"] != url or asset["state"] != "uploaded" or asset["size"] <= 0:
            raise ValueError(f"Invalid release asset: {name}")
        digest = asset["digest"]
        if not digest or not re.fullmatch("sha256:[0-9a-f]{64}", digest):
            raise ValueError(f"Missing SHA-256 for {name}")
        sha256 = digest.removeprefix("sha256:")
        if f"{sha256}  {name}" not in checksums.splitlines():
            raise ValueError(f"{name} does not match signed checksums")
        platforms[platform] = {"url": url, "sha256": sha256, "size": asset["size"]}
    return {
        "schema": 1,
        "channel": version.channel,
        "version": version.text,
        "publishedAt": release["published_at"],
        "commit": commit,
        "platforms": platforms,
    }


def main():
    version = Version.parse(sys.argv[1])
    feed = manifest(version, sys.argv[2], json.load(sys.stdin), Path("SHA256SUMS.txt").read_text())
    path = Path(f"{version.channel}.json")
    if path.exists():
        previous = json.loads(path.read_text())
        old = Version.parse(previous["version"])
        if old.channel != version.channel or old.key > version.key or (old == version and previous != feed):
            raise ValueError(f"Refusing to replace {old.tag} with {version.tag}")
    path.write_text(json.dumps(feed, indent=2) + "\n")


if __name__ == "__main__":
    main()
