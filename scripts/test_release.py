"""Exercise the release workflow offline in a temporary Git repository."""

from contextlib import chdir
from datetime import UTC, datetime
import os
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory
import tomllib
import unittest
from unittest.mock import patch

from release_feed import manifest
from release_retention import expired_nightlies
from release_version import Version, cargo_version, git, prepare


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        scripts = Path(__file__).resolve().parent
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        git("init", "-b", "main")
        git("config", "user.name", "Release test")
        git("config", "user.email", "test@example.org")
        git("config", "commit.gpgsign", "false")
        git("config", "tag.gpgsign", "false")
        Path("scripts").mkdir()
        for name in ("bump-version.py", "release_version.py"):
            shutil.copyfile(scripts / name, Path("scripts") / name)
        package = 'name = "lumen"\nversion = "0.0.1-rc.4"\n'
        Path("Cargo.toml").write_text("[package]\n" + package)
        Path("Cargo.lock").write_text("[[package]]\n" + package)
        git("add", "Cargo.toml", "Cargo.lock", "scripts")
        git("commit", "-m", "Initial release candidate")
        git("tag", "v0.0.1-rc.4")
        updater = Path("crates/lumen-updater/Cargo.toml")
        updater.parent.mkdir(parents=True)
        updater.touch()
        git("add", str(updater))
        git("commit", "-m", "Add updater")
        self.published = {cargo_version()}
        self.enterContext(patch("release_version.published_tags", return_value=self.published))

    def plan(self, mode, version="", source="", run=123, target="", bump="patch"):
        git("checkout", "-q", "main")
        output = Path("outputs")
        output.write_text("")
        with patch.dict(os.environ, RELEASE_MODE=mode, INPUT_VERSION=version, INPUT_SOURCE=source,
                        INPUT_BUMP=bump, NIGHTLY_TARGET=target, GITHUB_RUN_NUMBER=str(run),
                        GITHUB_OUTPUT=str(output)):
            prepare()
        result = dict(line.split("=", 1) for line in output.read_text().splitlines())
        if result:
            self.assertEqual(result["ref"], git("rev-parse", "HEAD"))
            self.assertEqual(result["version"], cargo_version().text)
            lock = tomllib.loads(Path("Cargo.lock").read_text())
            self.assertEqual(result["version"], lock["package"][0]["version"])
        return result

    def test_nightly_skips_unchanged_source_and_recovers_pending_tag(self):
        release = self.plan("nightly")
        self.assertRegex(release["version"], r"^0\.0\.1-nightly\.[0-9]{8}\.123$")
        self.assertNotIn("main", release)
        self.assertEqual(git("rev-parse", "HEAD^"), git("rev-parse", "main"))
        git("tag", release["tag"])
        retry = self.plan("nightly", run=124)
        self.assertEqual(release["ref"], retry["ref"])
        self.assertNotIn("push", retry)
        self.published.add(cargo_version())
        self.assertEqual(self.plan("nightly", run=125), {})
        git("commit", "--allow-empty", "-m", "New work")
        self.assertTrue(self.plan("nightly", run=126)["version"].endswith(".126"))

    def test_stable_target_and_overrides(self):
        direct = self.plan("direct")
        self.assertEqual(direct["ref"], direct["main"])
        git("tag", direct["tag"])
        self.published.add(cargo_version())
        nightly = self.plan("nightly")
        self.assertTrue(nightly["version"].startswith("0.0.2-nightly."))
        self.assertEqual(nightly["previous_stable"], "v0.0.1")
        self.assertTrue(self.plan("nightly", target="1.0.0")["version"].startswith("1.0.0-nightly."))
        self.assertEqual(self.plan("rc", bump="minor")["version"], "0.1.0-rc.1")
        with self.assertRaises(ValueError):
            self.plan("stable")  # The old candidate is superseded.

    def test_no_promotion_before_first_updater_build(self):
        with self.assertRaisesRegex(ValueError, "updater"):
            self.plan("stable")

    def test_promotion_preserves_approved_source_after_main_moves(self):
        candidate = self.plan("rc")
        self.assertEqual(candidate["version"], "0.0.1-rc.5")
        self.assertNotIn("main", candidate)
        git("tag", candidate["tag"])
        self.assertEqual(self.plan("rc")["ref"], candidate["ref"])
        self.published.add(cargo_version())
        git("checkout", "main")
        Path("new-work").touch()
        git("add", "new-work")
        git("commit", "-m", "Not approved")
        stable = self.plan("stable")
        self.assertEqual(stable["version"], "0.0.1")
        self.assertEqual(git("rev-parse", "HEAD^"), candidate["ref"])
        self.assertEqual(git("diff", "--name-only", "HEAD^", "HEAD"), "Cargo.lock\nCargo.toml")
        self.assertFalse(Path("new-work").exists())
        self.assertEqual(git("diff", "--name-only", "main", stable["main"]), "Cargo.lock\nCargo.toml")
        with self.assertRaisesRegex(ValueError, "updater"):
            self.plan("stable", source="v0.0.1-rc.4")

    def test_rejects_mismatched_and_invalid_versions(self):
        for version in ("0.0.1-rc.0", "0.0.1-rc.01", "00.0.1", "0.0.1-nightly.20270229.1",
                        "1.2.3-nightly.20270101.01", "1.2.3\nref=main", "65536.0.0"):
            with self.subTest(version=version), self.assertRaises(ValueError):
                Version.parse(version)
        with self.assertRaises(ValueError):
            self.plan("nightly", "0.0.1-rc.7")
        with self.assertRaises(ValueError):
            self.plan("stable", source="v0.0.1-rc.7")
        exact = self.plan("rc", "0.0.1-rc.7", source=git("rev-parse", "main"))
        self.assertEqual(exact["tag"], "v0.0.1-rc.7")


class FeedTest(unittest.TestCase):
    def setUp(self):
        self.version = Version.parse("1.2.3-nightly.20270102.123")
        self.commit = "a" * 40
        self.release = {"tag_name": self.version.tag, "draft": False, "prerelease": True,
                        "published_at": "2027-01-02T03:17:00Z", "assets": []}
        self.checksums = ""
        self.platforms = {}
        for index, (platform, suffix) in enumerate([
            ("windows-x86_64", "x86_64-windows-setup.exe"),
            ("linux-x86_64-appimage", "x86_64.AppImage"),
            ("macos-aarch64", "aarch64-macos.zip"),
        ], 1):
            name = f"lumen-{self.version.tag}-{suffix}"
            url = f"https://github.com/zekurio/lumen/releases/download/{self.version.tag}/{name}"
            digest = str(index) * 64
            self.release["assets"].append({"name": name, "browser_download_url": url, "state": "uploaded",
                                           "digest": f"sha256:{digest}", "size": index})
            self.checksums += f"{digest}  {name}\n"
            self.platforms[platform] = {"url": url, "sha256": digest, "size": index}

    def test_feed_matches_verified_installers(self):
        self.assertEqual(manifest(self.version, self.commit, self.release, self.checksums), {
            "schema": 1, "channel": "nightly", "version": self.version.text,
            "publishedAt": "2027-01-02T03:17:00Z", "commit": self.commit, "platforms": self.platforms,
        })

    def test_retention_protects_active_feed_and_non_nightlies(self):
        old = "v1.2.3-nightly.20270101.1"
        releases = [
            {**self.release, "tag_name": old},
            self.release,
            {**self.release, "tag_name": "v1.2.3-nightly.20270102.124"},
            {**self.release, "tag_name": "v1.2.3-rc.1"},
            {**self.release, "tag_name": "v1.2.2", "prerelease": False},
            {**self.release, "tag_name": old, "draft": True},
            {**self.release, "tag_name": old, "published_at": "2027-02-01T00:00:00Z"},
        ]
        now = datetime(2027, 2, 10, tzinfo=UTC)
        self.assertEqual(list(expired_nightlies(self.version, releases, now)), [old])

    def test_rejects_unverified_release_assets(self):
        for change in ({"digest": "sha256:" + "0" * 64}, {"state": "pending"},
                       {"browser_download_url": "https://example.org/setup.exe"}, {"size": 0}):
            with patch.dict(self.release["assets"][0], change), self.assertRaises(ValueError):
                manifest(self.version, self.commit, self.release, self.checksums)
        self.release["assets"].pop()
        with self.assertRaises(KeyError):
            manifest(self.version, self.commit, self.release, self.checksums)


if __name__ == "__main__":
    unittest.main()
