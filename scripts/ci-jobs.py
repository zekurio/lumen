"""Select GitHub Actions jobs from the complete PR or push diff."""

import json
import os
import subprocess
from fnmatch import fnmatchcase

NIX = {"linux", "macos"}
BUILD = NIX | {"windows", "packaging"}
ALL = BUILD | {"audit"}

# First match wins. Keep platform exceptions above shared build inputs.
RULES = [
    (("Cargo.toml", "crates/*/Cargo.toml", "Cargo.lock", ".github/workflows/ci.yml", "scripts/ci-jobs.py"), ALL),
    (("packaging/windows/*", "scripts/*windows.*", "tests/windows-*", "assets/logo/*.ico"), {"windows"}),
    (("packaging/macos/*", "scripts/*macos.*", "tests/macos-*", "assets/logo/lumen-icon-1024.png"), {"macos"}),
    (("scripts/package-linux*.sh", "scripts/package-appimage.sh", "packaging/linux/nfpm.yaml"), {"packaging"}),
    (("packaging/linux/*", "assets/logo/lumen-icon-24.png", "assets/logo/lumen-icon-64.png"), {"linux", "packaging"}),
    (("assets/logo/lumen-icon-256.png",), BUILD),
    (("assets/logo/lumen-icon-*.png",), NIX | {"packaging"}),
    (("flake.nix", "flake.lock", "scripts/check-rune-pins.py", ".github/workflows/nix.yml"), NIX),
    (("docs/*", "*.md", ".github/*", ".gitignore", ".envrc",
      "scripts/bump-version.py", "scripts/release_*.py", "scripts/test_release*.py", "packaging/aur/*"), set()),
]


def jobs_for(path):
    for patterns, jobs in RULES:
        if any(fnmatchcase(path, pattern) for pattern in patterns):
            return jobs
    # Shared Rust, build.rs, assets and unrecognised inputs.
    return BUILD


def selected_jobs():
    base, head = os.environ["BASE"], os.environ["HEAD_SHA"]
    if not base or not base.strip("0"):  # Manual run or first push.
        return ALL
    separator = "..." if os.environ["GITHUB_EVENT_NAME"] == "pull_request" else ".."
    # Treat a move between platforms as a deletion plus an addition.
    diff = subprocess.run(
        ["git", "diff", "--name-only", "--no-renames", "-z", base + separator + head, "--"],
        stdout=subprocess.PIPE,
    )
    if diff.returncode:  # A force-push may have made the old tip unreachable.
        return ALL
    jobs = set()
    for path in diff.stdout.split(b"\0"):
        if path:
            jobs.update(jobs_for(os.fsdecode(path)))
    return jobs


if __name__ == "__main__":
    selected = selected_jobs()
    for job in ("audit", "windows", "packaging"):
        print(f"{job}={json.dumps(job in selected)}")
    runners = {"linux": "ubuntu-latest", "macos": "macos-latest"}
    print("nix=" + json.dumps([runner for job, runner in runners.items() if job in selected]))
