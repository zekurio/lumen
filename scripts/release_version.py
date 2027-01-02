#!/usr/bin/env python3
"""Plan a release and prepare local commits. Only the workflow pushes after checks."""

from dataclasses import dataclass
from datetime import UTC, datetime
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib


NUMBER = r"(?:0|[1-9][0-9]*)"
VERSION = re.compile(
    rf"({NUMBER}\.{NUMBER}\.{NUMBER})(?:-rc\.([1-9][0-9]*)|-nightly\.([0-9]{{8}})\.([1-9][0-9]*))?"
)


@dataclass(frozen=True)
class Version:
    text: str
    base: str
    channel: str
    # Compare only within one channel. In particular, RCs never block nightlies.
    key: tuple[int, ...]

    @classmethod
    def parse(cls, text):
        match = VERSION.fullmatch(text)
        if not match:
            raise ValueError(f"Invalid release version: {text!r}")
        base, rc, day, run = match.groups()
        core = tuple(map(int, base.split(".")))
        if max(core) > 65535:
            raise ValueError("Version components must fit Windows version resources")
        if day:
            datetime.strptime(day, "%Y%m%d")
            return cls(text, base, "nightly", (*core, int(day), int(run)))
        if rc:
            return cls(text, base, "rc", (*core, int(rc)))
        return cls(text, base, "stable", core)

    @property
    def tag(self):
        return "v" + self.text


def next_base(stable, current, bump):
    if not stable:
        return current.base  # Bootstrap from the checked-in 0.0.1-rc.4.
    major, minor, patch = stable.key
    return {
        "patch": f"{major}.{minor}.{patch + 1}",
        "minor": f"{major}.{minor + 1}.0",
        "major": f"{major + 1}.0.0",
    }[bump]


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def cargo_version():
    return Version.parse(tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"])


def latest_version(versions, channel):
    return max((v for v in versions if v.channel == channel), key=lambda v: v.key, default=None)


def select(mode, requested, source, bump, published, tags, main, day, run):
    """Return (version, source ref), or None for an unchanged nightly."""
    if mode not in ("nightly", "rc", "stable", "direct"):
        raise ValueError(f"Unknown release mode: {mode}")
    stable = latest_version(published, "stable")
    target = Version.parse(requested or next_base(stable, cargo_version(), bump))
    channel = "stable" if mode == "direct" else mode
    if target.channel not in ("stable", channel):
        raise ValueError("Version does not match the selected release channel")
    ref = main
    if mode == "stable":
        candidates = [v for v in published if v.channel == "rc" and (not requested or v.base == requested)]
        if source:
            candidates = [v for v in candidates if v.tag == source]
        if not candidates:
            raise ValueError("No matching published RC. Select direct to release main instead.")
        approved = max(candidates, key=lambda v: v.key)
        target = Version.parse(approved.base)
        ref = f"refs/tags/{approved.tag}"
    elif mode == "rc" and source:
        if not re.fullmatch("[0-9a-f]{40}", source):
            raise ValueError("RC source must be a full commit SHA from main")
        git("merge-base", "--is-ancestor", source, main)
        ref = source
    elif source:
        raise ValueError("Only stable promotion and RC builds accept a source")

    if stable and target.key[:3] <= stable.key:
        raise ValueError(f"Target must be newer than published stable {stable.tag}")
    latest = latest_version(published, channel)
    previous = latest_version((v for v in tags if v.base == target.base), channel)
    if mode == "rc" and target.channel == "stable":
        number = previous.key[-1] if previous else 0
        if not previous or previous in published:
            number += 1
        target = Version.parse(f"{target.base}-rc.{number}")
    if mode == "nightly" and target.channel == "stable":
        if previous and git("rev-parse", f"refs/tags/{previous.tag}^") == main:
            if previous in published:
                return None
            target = previous  # Tagged but not published: retry the exact build.
        else:
            target = Version.parse(f"{target.base}-nightly.{day}.{run}")
    if mode == "nightly" and requested == target.text and target not in tags:
        raise ValueError("Exact nightly versions are only for recovery. Supply an X.Y.Z target.")
    if target in published:
        raise ValueError(f"{target.tag} is already published")
    if latest and latest.key > target.key:
        raise ValueError(f"Refusing to roll back {channel} from {latest.tag}")
    if target in tags:
        pending = f"refs/tags/{target.tag}"
        if (source or mode == "stable") and git("rev-parse", pending + "^") != git("rev-parse", ref + "^{commit}"):
            raise ValueError("Pending tag has a different source")
        ref = pending
    return target, ref


def version_commit(ref, version):
    git("checkout", "--detach", ref)
    if cargo_version() != version:
        subprocess.run([sys.executable, "scripts/bump-version.py", version.text], check=True)
        git("commit", "-m", f"chore: release {version.tag}", "--", "Cargo.toml", "Cargo.lock")
    return git("rev-parse", "HEAD")


def published_tags():
    releases = subprocess.check_output([
        "gh", "api", "--paginate", "repos/{owner}/{repo}/releases?per_page=100",
        "--jq", ".[] | select(.draft == false) | .tag_name",
    ], text=True).splitlines()
    return {Version.parse(t[1:]) for t in releases if t.startswith("v") and VERSION.fullmatch(t[1:])}


def prepare():
    main = git("rev-parse", "HEAD")
    tags = {Version.parse(t[1:]) for t in git("tag", "--list", "v*").splitlines() if VERSION.fullmatch(t[1:])}
    published = published_tags()
    if not published <= tags:
        raise ValueError("A published release tag is missing from this checkout")
    mode = os.environ["RELEASE_MODE"]
    requested = os.environ.get("INPUT_VERSION") or (os.getenv("NIGHTLY_TARGET", "") if mode == "nightly" else "")
    plan = select(mode, requested, os.getenv("INPUT_SOURCE", ""), os.getenv("INPUT_BUMP") or "patch",
                  published, tags, main, datetime.now(UTC).strftime("%Y%m%d"), os.environ["GITHUB_RUN_NUMBER"])
    if not plan:
        print(f"Nightly already published for {main}")
        return
    version, source = plan
    if not git("ls-tree", "--name-only", source, "--", "crates/lumen-updater/Cargo.toml"):
        raise ValueError(f"{source} predates the updater. Cut a new RC or release main directly.")
    outputs = {"version": version.text, "tag": version.tag, "channel": version.channel}
    stable = latest_version(published, "stable")
    if stable:
        outputs["previous_stable"] = stable.tag
    if version in tags:
        git("checkout", "--detach", source)
        if cargo_version() != version:
            raise ValueError("Pending tag and Cargo.toml disagree")
    else:
        # A promoted RC may predate main. Never merge newer changes into its tag.
        if version.channel == "stable":
            outputs["main"] = version_commit(main, version)
        if source != main or version.channel != "stable":
            version_commit(source, version)
        outputs["push"] = "true"
    outputs["ref"] = git("rev-parse", "HEAD")
    print(f"Prepared {version.tag} from {source}: {outputs['ref']}")
    with open(os.environ["GITHUB_OUTPUT"], "a") as out:
        for name, value in outputs.items():
            print(f"{name}={value}", file=out)


if __name__ == "__main__":
    prepare()
