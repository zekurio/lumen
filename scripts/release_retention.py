#!/usr/bin/env python3
"""Prune old nightly prereleases only after their replacement is live."""

from datetime import UTC, datetime, timedelta
import json
import subprocess
import sys

from release_version import Version


def expired_nightlies(current, releases, now):
    if current.channel != "nightly":
        raise ValueError("Retention requires a newly published nightly")
    cutoff = now - timedelta(days=30)
    for release in releases:
        tag = release["tag_name"]
        if release["draft"] or not release["prerelease"] or not tag.startswith("v"):
            continue
        try:
            version = Version.parse(tag[1:])
        except ValueError:
            continue
        if version.channel != "nightly" or version.key >= current.key:
            continue
        if datetime.fromisoformat(release["published_at"]) < cutoff:
            yield tag


def main():
    current = Version.parse(sys.argv[1])
    pages = json.loads(subprocess.check_output([
        "gh", "api", "--paginate", "--slurp", "repos/{owner}/{repo}/releases?per_page=100",
    ]))
    releases = (release for page in pages for release in page)
    for tag in expired_nightlies(current, releases, datetime.now(UTC)):
        subprocess.run(["gh", "release", "delete", tag, "--yes", "--cleanup-tag"], check=True)


if __name__ == "__main__":
    main()
