# Releasing

Lumen uses a single long-lived branch (`main`) for stable releases and release candidates. Releases are cut on demand by the **release** workflow (`.github/workflows/release.yml`), tagged `vX.Y.Z` or `vX.Y.Z-rc.N`, and named after the tag.

## Cutting a release

Dispatch the **release** workflow from the Actions tab on `main`. Choose a `bump` (`patch`, `minor`, or `major`) or pass an exact `version` override such as `0.2.0` or `0.2.0-rc.1`.

The workflow runs five steps:

1. **Preflight and tag.** Computes or recovers the version from `Cargo.toml`, updates `Cargo.toml` and `Cargo.lock` with `scripts/bump-version.py`, and creates a local `chore: release vX.Y.Z` commit when the version changed. It runs `nix flake check --all-systems` on that exact commit (covering Rune pins, `fmt`, `clippy --all-targets`, `cargo-nextest`, Linux metadata validation, and the release package build). Only after all checks pass does it push the commit and tag `vX.Y.Z` atomically with `git push --atomic`. If `main` moved during verification, the push fails cleanly and the next run tests the new head.
2. **Build Linux (`x86_64`).** Compiles the release binary on `ubuntu-24.04` (glibc 2.39 and `libmpv2` so binaries run across Ubuntu 24.04+, Debian 13+, Fedora 40+, Arch, and openSUSE Tumbleweed) and produces five release artifacts:
   - `lumen_<ver>_amd64.deb` (Debian, Ubuntu, Mint, Pop!_OS) via `nfpm` ([packaging/linux/nfpm.yaml](../packaging/linux/nfpm.yaml))
   - `lumen-<ver>-1.x86_64.rpm` (Fedora and openSUSE via soname dependencies such as `libmpv.so.2()(64bit)`)
   - `lumen-<ver>-1-x86_64.pkg.tar.zst` (Arch Linux, installable directly with `pacman -U`)
   - `lumen-vX.Y.Z-x86_64.AppImage` (distro-agnostic, bundles `libmpv` and its non-system codecs via [scripts/package-appimage.sh](../scripts/package-appimage.sh))
   - `lumen-vX.Y.Z-x86_64-linux.tar.gz` (generic tarball with binary, desktop file, AppStream metainfo, icons, `LICENSE`, and `INSTALL.txt`)
   Nix users can also run `nix run github:zekurio/lumen/vX.Y.Z` directly from the tag, and [packaging/aur/PKGBUILD.in](../packaging/aur/PKGBUILD.in) provides a ready template for an AUR `lumen-bin` package.
3. **Build Windows (`x86_64`).** Fetch the pinned libmpv and LunarG Vulkan runtime archives, verify their SHA-256 digests and build the MSVC import library. Package Lumen, both DLLs and notices in a per-user NSIS installer (`-setup.exe`). Signing applies to the app and setup EXE when configured.
4. **Build macOS (`aarch64`).** Builds the standalone `Lumen.app` bundle via Nix (`nix build .#macos-app`, with `Info.plist`, `Lumen.icns`, `cacert.pem`, and relocated `Contents/Frameworks/` dylibs including MoltenVK), signs it, and packages `lumen-vX.Y.Z-aarch64-macos.dmg` and `.zip`.
5. **Publish GitHub Release.** Generates `SHA256SUMS.txt`, signs it with Minisign, verifies the signature against the pinned public key, asks GitHub for categorized release notes via `gh api repos/<owner>/<repo>/releases/generate-notes`, and publishes the release with every archive attached.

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

## Build cache

After changing dependencies or the Nix build, let the Linux and macOS checks on `main` finish uploading to R2 before dispatching a release. Starting both workflows together on a cold cache can compile the same dependencies twice.

A version bump alone should leave `nix eval --raw .#lumen-deps.drvPath` unchanged and change `nix eval --raw .#default.drvPath`. Only Crane's stub workspace uses `0.0.0`. The release package and tests use the version in `Cargo.toml`.

The app links against `mpv.out`. CI also caches `mpv.dev` for the development shell. If the shell rebuilds FFmpeg while the app gets a cache hit, check that `.#lumen-mpv-dev` is still in the upload list in [nix.yml](../.github/workflows/nix.yml).

## Recovery

The workflow converges on finishing an incomplete release instead of cutting a duplicate version:

- **Preflight checks fail:** the remote branch and tags are untouched. Fix `main` and dispatch again.
- **A build or publish job fails after tagging:** dispatch again without an override. Preflight detects that `vX.Y.Z` has no published GitHub Release and checks out the exact tagged commit to finish building and publishing it.
- **Bad notes on a published release:** delete the GitHub Release (keeping the tag) and dispatch again.

## Verify a download

For releases with signed checksums, save your download, `SHA256SUMS.txt` and
`SHA256SUMS.txt.minisig` in a fresh directory. From that directory, use
[Minisign](https://jedisct1.github.io/minisign/) on Windows or Linux to verify the manifest.

```sh
minisign -V -m SHA256SUMS.txt -P RWShFubYbHVOiCBrFBIUoKY9RS4xvZ2hDRXpTDL3k3yiyEm5AMRJSYIV
```

Continue only if verification succeeds and the trusted comment names the expected
Lumen release tag. On Linux, run `sha256sum --check --ignore-missing SHA256SUMS.txt`
and check that your exact filename appears with `OK`. On Windows, run
`Get-FileHash .\lumen-*-setup.exe -Algorithm SHA256` in PowerShell and compare the
hash with the line for that installer in the verified manifest. Ignore letter case.

The signature covers all listed downloads, including Linux packages and the
Windows installer. Package managers and Windows do not check it automatically.
The Nix binary cache uses its own signing key.

## Release signing key

The publish job requires the repository secret `RELEASE_MINISIGN_KEY_BASE64`.
It holds the base64-encoded Minisign Ed25519 secret key file. The job stops
before publication if signing or verification fails. To restore the secret
from 1Password, run the following in Bash with both CLIs authenticated.

```bash
set -eo pipefail
key=$(op read -n 'op://Personal/Lumen Release Signing/credential')
printf '%s' "${key:?Missing signing key}" | gh secret set RELEASE_MINISIGN_KEY_BASE64 --repo zekurio/lumen
unset key
```

When rotating the key, update the public key here and in the publish job together.
Keep the previous public key available for older releases.

## Platform status and signing secrets

Linux (`x86_64`) is the primary supported platform. Windows and macOS release archives are preview builds while platform integration items are tracked in [#1](https://github.com/zekurio/lumen/issues/1) (Windows) and [#2](https://github.com/zekurio/lumen/issues/2) (macOS).

Lumen's own source code and binaries are licensed under the [MIT License](../LICENSE). Prebuilt Windows and macOS archives bundle upstream `libmpv` builds (LGPL/GPL depending on upstream build configuration); keep their upstream source references and notices alongside binary distributions.

Platform signing and notarization are opt-in through repository secrets. When unset, Windows binaries remain unsigned and macOS bundles are ad-hoc signed so Apple Silicon can launch them locally.

For macOS, keep the Developer ID team and bundle identifier stable across updates. Keychain uses the app’s [designated requirement](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements) to recognize it. Ad-hoc signing ties that requirement to one build. Notarization checks the software for distribution.

To check an update, sign in with a test account on a disposable server, quit and reopen the same app, then replace it with the next build and reopen it twice. Check whether Keychain prompts again and whether the login survives each launch. Test the transition from a preview separately from an update between two Developer ID builds.

For Windows, configure both PFX secrets together. Packaging rejects partial
configuration and uses SignTool to verify the signature, trust chain and timestamp
on both executables. A self-signed certificate will fail on a clean runner.
For [public Windows signing](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options),
a hardware-backed or cloud signing provider needs its own integration in place of the PFX step.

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

## Local packaging

Each platform script runs locally as well as in CI:

- **Linux tarball:** `bash scripts/package-linux.sh 0.1.0 target/release/lumen dist`
- **Linux `.deb`, `.rpm`, Arch `.pkg.tar.zst`:** `nix shell nixpkgs#nfpm -c bash scripts/package-linux-distros.sh 0.1.0 target/release/lumen dist`
- **Linux AppImage (standard Linux host with `libmpv2`, `patchelf`, `file`):** `bash scripts/package-appimage.sh 0.1.0 target/release/lumen dist`
- **Windows x64.** Use PowerShell 7 with the MSVC toolchain, 7-Zip, Python 3.11+ and NSIS 3 (`makensis` on PATH). From the repository root run

  ```powershell
  .\scripts\fetch-libmpv-windows.ps1
  $env:LUMEN_MPV_LIB_DIR = (Resolve-Path target\libmpv).Path
  $env:PATH = "$env:LUMEN_MPV_LIB_DIR;$env:PATH"
  cargo build --release --locked -j 1
  $version = ((cargo metadata --locked --format-version 1 --no-deps | ConvertFrom-Json).packages | Where-Object name -eq "lumen").version
  .\scripts\package-windows.ps1 -Version $version -Binary target\release\lumen.exe -MpvDir $env:LUMEN_MPV_LIB_DIR -OutDir dist
  python -m pip install --require-hashes -r packaging/windows/requirements.txt
  python scripts/check-windows-package.py dist
  ```

  The pinned libmpv imports `vulkan-1.dll` even with software decoding. When updating the loader, use the x64 Components ZIP and digest from [LunarG](https://vulkan.lunarg.com/sdk/files.json) and retain its license. Windows CI verifies the installer payload and PE resources, checks that interactive setup closes automatically, and validates the Start Menu shortcut and Apps & Features metadata. It also tests the running-instance guard, silent upgrade and clean removal on a fresh runner.
- **macOS (`Lumen.app`):** `nix build .#macos-app` (produces a self-contained `result/Lumen.app`)
