<p align="center">
  <img src="assets/logo/lumen-icon-256.png" width="84" height="84" alt="Lumen icon" />
</p>

<h1 align="center">Lumen</h1>

<p align="center">
  Desktop client for <a href="https://siloserver.org">Silo</a>, written in Rust with <a href="https://github.com/anomalyco/rune">Rune</a> and libmpv.<br />
  Early development. Linux comes first, with Windows and macOS previews.
</p>

<p align="center">
  <a href="https://github.com/zekurio/lumen/actions/workflows/ci.yml"><img src="https://github.com/zekurio/lumen/actions/workflows/ci.yml/badge.svg" alt="CI status" /></a>
  <a href="https://github.com/zekurio/lumen/releases"><img src="https://img.shields.io/github/v/release/zekurio/lumen?include_prereleases" alt="GitHub release" /></a>
</p>

<p align="center">
  <a href="#get-started">Get started</a> ·
  <a href="#what-works">What works</a> ·
  <a href="docs/usage.md">User guide</a> ·
  <a href="docs/themes.md">Themes</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="https://github.com/zekurio/lumen/releases">Releases</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/detail-dark.png" />
    <img src="docs/images/detail-light.png" width="900" alt="Lumen series detail page with artwork, metadata, version summary, and episodes" />
  </picture>
</p>

## Get started

You need `x86_64` Linux and a [Silo](https://siloserver.org) server that supports the native v2 API and playback protocol v3.

### Linux packages

Download a build from [GitHub Releases](https://github.com/zekurio/lumen/releases) and [verify its signed checksum](docs/releasing.md#verify-a-download) before installing.

- Debian, Ubuntu, Mint, Pop!_OS: `sudo apt install ./lumen_*_amd64.deb`
- Fedora: enable RPM Fusion for `mpv-libs`, then `sudo dnf install ./lumen-*.x86_64.rpm`
- openSUSE: `sudo zypper install ./lumen-*.x86_64.rpm`
- Arch Linux, CachyOS, EndeavourOS: `sudo pacman -U ./lumen-*.pkg.tar.zst`
- AppImage, with `libmpv` bundled: `chmod +x lumen-*-x86_64.AppImage && ./lumen-*-x86_64.AppImage`
- Tarball, needs system `libmpv`: extract `lumen-*-x86_64-linux.tar.gz` and follow `INSTALL.txt`

### Nix

Run straight from GitHub:

```sh
nix run github:zekurio/lumen
```

Or install the binary and its `dev.zekurio.Lumen` desktop entry:

```sh
nix profile add github:zekurio/lumen
```

You can pass a server URL on launch instead of typing it on the start screen:

```sh
nix run github:zekurio/lumen -- --server https://media.example.org
```

### Windows and macOS previews

On Windows `x86_64`, run the `-setup.exe` installer from Releases. It installs per user under `%LOCALAPPDATA%\Programs\Lumen`, adds a Start Menu entry, and needs the Microsoft Visual C++ 2015-2022 Redistributable x64. Uninstalling from Windows Settings removes the app and keeps your [settings, themes and cache](docs/usage.md#local-files).

Apple Silicon macOS preview builds are also on Releases. Track remaining platform work in [#1](https://github.com/zekurio/lumen/issues/1) and [#2](https://github.com/zekurio/lumen/issues/2).

## What works

- Sign in through browser approval or username and password, then switch profiles and unlock PINs. Refresh tokens stay in Linux Secret Service, Windows Credential Manager, or macOS Keychain; plain preferences live in `connection.toml`.
- Browse home shelves in your profile's order, filter libraries by genre or year, flip between grid and list views, and search across libraries with `Ctrl+K`, or `⌘K` on macOS. Detail pages handle version switching, watchlists, cast and crew, and episodes.
- Silo picks direct play, remuxing, or transcoding from the capabilities Lumen reports. In the player, you can switch quality, audio, and subtitles, scrub with trickplay thumbnails, search configured subtitle providers and save tracks back to Silo, and skip intros or credits.
- [Host or join a Watch Party](docs/usage.md#watch-parties) with a room code or invitation. Pick a title together, vote on suggestions and watch in sync.
- Customise colours in Settings → Appearance. By default Lumen follows your server's accent colour, or you can pick presets, pair separate light and dark variants, tweak OKLCH seeds, and load custom TOML files from your themes folder. Lumen reloads them as they change, so it can follow your wallpaper with [matugen](docs/themes.md#colours-from-your-wallpaper-with-matugen). See [docs/themes.md](docs/themes.md).

On Linux and macOS, the GPU decodes and draws video in up to 4K. HDR10, HLG and Dolby Vision show in HDR on Linux when a Wayland compositor supports it, and are tone-mapped otherwise. On macOS they are always tone-mapped for now. Dolby Vision profile 5 needs an FFmpeg with the `libplacebo` filter, which the Nix package and the macOS app include. On Windows, and without a suitable GPU driver, video is still capped at 1920×1080 SDR.

See the [User guide](docs/usage.md) for sign-in steps, keyboard shortcuts, and config paths.

## Documentation

| Doc | Contents |
| --- | --- |
| [User guide](docs/usage.md) | Sign-in, browsing, playback controls, shortcuts, and local files |
| [Themes](docs/themes.md) | Built-in presets, OKLCH seeds, custom TOML files, live reload, and matugen |
| [Contributing](CONTRIBUTING.md) | Nix dev shell, headless renders, checks, CI, and live smoke tests |
| [Releasing](docs/releasing.md) | Release workflow, `changelog:*` labels, packaging, and signing |
| [Security](SECURITY.md) | Private vulnerability reporting |
| [AGENTS.md](AGENTS.md) | Codebase map and upstream Silo playback docs |

## License

MIT. See [LICENSE](LICENSE). The Windows and macOS release archives bundle `libmpv`, which remains under its upstream LGPL and GPL licenses.
