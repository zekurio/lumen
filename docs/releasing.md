# Releasing

Lumen uses a single long-lived branch (`main`) for stable releases and release candidates. Releases are cut on demand by the **release** workflow (`.github/workflows/release.yml`), tagged `vX.Y.Z` or `vX.Y.Z-rc.N`, and named after the tag.

## Cutting a release

Dispatch the **release** workflow from the Actions tab on `main`. Choose a `bump` (`patch`, `minor`, or `major`) or pass an exact `version` override such as `0.2.0` or `0.2.0-rc.1`.

The workflow runs five steps:

1. **Preflight and tag.** Computes or recovers the version from `Cargo.toml`, updates `Cargo.toml` and `Cargo.lock` with `scripts/bump-version.py`, and creates a local `chore: release vX.Y.Z` commit when the version changed. It runs `scripts/check-rune-pins.py --require-rune-manifest`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo check --release --locked`, and `cargo check --release --tests --locked` on that exact commit. Only after all checks pass does it push the commit and tag `vX.Y.Z` atomically with `git push --atomic`. If `main` moved during verification, the push fails cleanly and the next run tests the new head.
2. **Build Linux (`x86_64`).** Compiles the release binary on `ubuntu-24.04` (glibc 2.39 and `libmpv2` so binaries run across Ubuntu 24.04+, Debian 13+, Fedora 40+, Arch, and openSUSE Tumbleweed) and produces five release artifacts:
   - `lumen_<ver>_amd64.deb` (Debian, Ubuntu, Mint, Pop!_OS) via `nfpm` ([packaging/linux/nfpm.yaml](../packaging/linux/nfpm.yaml))
   - `lumen-<ver>-1.x86_64.rpm` (Fedora and openSUSE via soname dependencies such as `libmpv.so.2()(64bit)`)
   - `lumen-<ver>-1-x86_64.pkg.tar.zst` (Arch Linux, installable directly with `pacman -U`)
   - `lumen-vX.Y.Z-x86_64.AppImage` (distro-agnostic, bundles `libmpv` and its non-system codecs via [scripts/package-appimage.sh](../scripts/package-appimage.sh))
   - `lumen-vX.Y.Z-x86_64-linux.tar.gz` (generic tarball with binary, desktop file, AppStream metainfo, icons, `LICENSE`, and `INSTALL.txt`)
   Nix users can also run `nix run github:zekurio/lumen/vX.Y.Z` directly from the tag, and [packaging/aur/PKGBUILD.in](../packaging/aur/PKGBUILD.in) provides a ready template for an AUR `lumen-bin` package.
3. **Build Windows (`x86_64`).** Fetches the pinned, SHA-256-verified `libmpv` dev archive (`scripts/fetch-libmpv-windows.ps1`), builds `mpv.lib`, compiles `lumen.exe`, and packs `lumen.exe` + `libmpv-2.dll` into `lumen-vX.Y.Z-x86_64-windows.zip` (`scripts/package-windows.ps1`).
4. **Build macOS (`aarch64`).** Builds the standalone `Lumen.app` bundle via Nix (`nix build .#macos-app`, with `Info.plist`, `Lumen.icns`, `cacert.pem`, and relocated `Contents/Frameworks/` dylibs), signs it, and packages `lumen-vX.Y.Z-aarch64-macos.dmg` and `.zip`.
5. **Publish GitHub Release.** Generates `SHA256SUMS.txt`, asks GitHub for categorized release notes via `gh api repos/<owner>/<repo>/releases/generate-notes`, and publishes the release with every archive attached.

## Release candidates

Pass an exact version such as `0.2.0-rc.1`. The workflow marks the GitHub Release as a prerelease (`make_latest: false`). After a published release candidate, pass the next version explicitly (for example `0.2.0-rc.2` or `0.2.0`).

## Changelog policy

Release notes are generated from pull requests merged since the previous release using the categories in [.github/release.yml](../.github/release.yml). Add one `changelog:*` label to each pull request:

| Label | Section |
| --- | --- |
| `changelog:breaking` | Breaking changes |
| `changelog:feature` | Features |
| `changelog:bugfix` | Bug fixes |
| `changelog:performance` | Performance |
| `changelog:improvement` | Improvements |
| `changelog:documentation` | Documentation |
| `changelog:other` | Other changes |
| `changelog:skip` | Excluded from release notes |

Unlabelled pull requests fall into **Other changes** through the `"*"` catch-all so nothing is dropped silently. Keeping squash merge enabled on `main` gives one clean release-note entry per pull request. Commits pushed straight to `main` without a pull request appear only in GitHub's full changelog comparison link.

## Version policy

`Cargo.toml` (`[package].version`) is the single source of truth. `flake.nix` reads it directly, `scripts/bump-version.py` keeps `Cargo.lock` in sync, and the release workflow is the only thing that bumps it.

## Recovery

The workflow converges on finishing an incomplete release instead of cutting a duplicate version:

- **Preflight checks fail:** the remote branch and tags are untouched. Fix `main` and dispatch again.
- **A build or publish job fails after tagging:** dispatch again without an override. Preflight detects that `vX.Y.Z` has no published GitHub Release and checks out the exact tagged commit to finish building and publishing it.
- **Bad notes on a published release:** delete the GitHub Release (keeping the tag) and dispatch again.

## Platform status and signing secrets

Linux (`x86_64`) is the primary supported platform. Windows and macOS release archives are preview builds while platform integration items are tracked in [#1](https://github.com/zekurio/lumen/issues/1) (Windows) and [#2](https://github.com/zekurio/lumen/issues/2) (macOS).

Lumen's own source code and binaries are licensed under the [MIT License](../LICENSE). Prebuilt Windows and macOS archives bundle upstream `libmpv` builds (LGPL/GPL depending on upstream build configuration); keep their upstream source references and notices alongside binary distributions.

Signing and notarization are opt-in through repository secrets. When unset, Windows binaries remain unsigned and macOS bundles are ad-hoc signed so Apple Silicon can launch them locally.

| Platform | Secret | Purpose |
| --- | --- | --- |
| Windows | `WINDOWS_CERT_PFX_BASE64` | Base64-encoded Authenticode `.pfx` certificate |
| Windows | `WINDOWS_CERT_PASSWORD` | Password for the `.pfx` certificate |
| macOS | `APPLE_CERT_P12_BASE64` | Base64-encoded Developer ID Application `.p12` |
| macOS | `APPLE_CERT_PASSWORD` | Password for the `.p12` certificate |
| macOS | `APPLE_SIGNING_IDENTITY` | `codesign` identity name (for example `Developer ID Application: ...`) |
| macOS | `APPLE_NOTARY_KEY_BASE64` | Base64-encoded App Store Connect API `.p8` key |
| macOS | `APPLE_NOTARY_KEY_ID` | App Store Connect API key ID |
| macOS | `APPLE_NOTARY_ISSUER_ID` | App Store Connect issuer UUID |
| macOS | `SPARKLE_PRIVATE_KEY` | Base64-encoded 32-byte Sparkle Ed25519 seed, separate from the Apple credentials |

### Standalone macOS updates

Generate a dedicated key once with Sparkle 2.11.0’s `bin/generate_keys --account dev.zekurio.Lumen`.
Export it privately with `bin/generate_keys --account dev.zekurio.Lumen -x <private-file>`.
Store the file contents as the Actions secret above, keep a secure backup and remove the temporary export.
Keep this key stable across releases. Losing it requires a manual reinstall for existing users.

When the secret is present, the release job embeds Sparkle and derives the public key.
Stable releases publish a signed [appcast](https://github.com/zekurio/lumen/releases/latest/download/appcast.xml)
pointing to the final signed ZIP. Release candidates can use that feed but never replace it.
Keep the secret configured for every subsequent release. A stable release without it breaks the latest feed URL.
Nix packages and builds without the key have no updater.

Configure all six Apple secrets for public distribution. The job notarizes the app, staples its
ticket before creating the final ZIP and disk image, then signs and notarizes the disk image.
Sparkle signatures authenticate updates independently of Gatekeeper.

To smoke test, install an earlier update-enabled build in Applications and select
**Lumen → Check for Updates…** after publishing a newer stable build. Verify the
version after the relaunch and check again to confirm no newer version is offered.

## Local packaging

Each platform script runs locally as well as in CI:

- **Linux tarball:** `bash scripts/package-linux.sh 0.1.0 target/release/lumen dist`
- **Linux `.deb`, `.rpm`, Arch `.pkg.tar.zst`:** `nix shell nixpkgs#nfpm -c bash scripts/package-linux-distros.sh 0.1.0 target/release/lumen dist`
- **Linux AppImage (standard Linux host with `libmpv2`, `patchelf`, `file`):** `bash scripts/package-appimage.sh 0.1.0 target/release/lumen dist`
- **Windows (PowerShell):** `scripts\fetch-libmpv-windows.ps1` then `scripts\package-windows.ps1 -Version 0.1.0 -Binary target\release\lumen.exe -MpvDir target\libmpv -OutDir dist`
- **macOS (`Lumen.app`):** `nix build .#macos-app` (produces a self-contained `result/Lumen.app`)
