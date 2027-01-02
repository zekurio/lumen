<p align="center">
  <img src="assets/logo/lumen-icon-256.png" width="80" height="80" alt="Lumen icon" />
</p>

<h1 align="center">Lumen</h1>

<p align="center">
  Native desktop media client for <a href="https://siloserver.org">Silo</a>, built in Rust with <a href="https://github.com/anomalyco/rune">Rune</a> and libmpv.<br />
  Linux first, with Windows and macOS previews.
</p>

<p align="center">
  <a href="https://github.com/zekurio/lumen/actions/workflows/ci.yml"><img src="https://github.com/zekurio/lumen/actions/workflows/ci.yml/badge.svg" alt="CI status" /></a>
  <a href="https://github.com/zekurio/lumen/releases"><img src="https://img.shields.io/github/v/release/zekurio/lumen?include_prereleases" alt="GitHub release" /></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="docs/usage.md">User guide</a> ·
  <a href="docs/themes.md">Themes</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="https://github.com/zekurio/lumen/releases">Releases</a>
</p>

## Install

Requires a [Silo](https://siloserver.org) server supporting the native v2 API and playback protocol v3.

Choose a [release](https://github.com/zekurio/lumen/releases) for your platform. Stable builds have a plain version such as `v0.0.1`. Nightlies include `-nightly.` and follow development on `main`. An installer with `-rc.` follows candidates for that version, then switches to Stable. Change channels in [Settings → About & updates](docs/usage.md#updates). If your build predates the updater, install a newer build manually once.

### Linux

Download a package from [GitHub Releases](https://github.com/zekurio/lumen/releases) and [verify its checksum](docs/releasing.md#verify-a-download):

- Debian, Ubuntu, Mint, Pop!_OS: `sudo apt install ./lumen_*_amd64.deb`
- Fedora (enable RPM Fusion for `mpv-libs` first): `sudo dnf install ./lumen-*.x86_64.rpm`
- openSUSE: `sudo zypper install ./lumen-*.x86_64.rpm`
- Arch Linux, CachyOS, EndeavourOS: `sudo pacman -U ./lumen-*.pkg.tar.zst`
- AppImage (bundles `libmpv`): `chmod +x lumen-*-x86_64.AppImage && ./lumen-*-x86_64.AppImage`
- Tarball (uses system `libmpv`): extract `lumen-*-x86_64-linux.tar.gz` and follow `INSTALL.txt`

### Nix

```sh
nix run github:zekurio/lumen
nix profile add github:zekurio/lumen
```

Pass `--server` to skip the server prompt:

```sh
nix run github:zekurio/lumen -- --server https://media.example.org
```

### Windows and macOS

- **Windows (`x86_64`).** Run the `-setup.exe` installer from Releases. It installs per user under `%LOCALAPPDATA%\Programs\Lumen`, adds a Start Menu entry, and requires the Microsoft Visual C++ 2015-2022 Redistributable (x64). Uninstalling keeps your [settings, themes, and cache](docs/usage.md#local-files).
- **macOS (Apple Silicon).** Preview `.dmg` builds are published on Releases.

Platform tracking: [#1](https://github.com/zekurio/lumen/issues/1) (Windows), [#2](https://github.com/zekurio/lumen/issues/2) (macOS).

## Features

- **[Requests](docs/usage.md#request-films-and-series)** let you find films and series your server doesn’t have, ask for them and follow the download.
- **[TV mode](docs/usage.md#tv-mode)** enlarges the interface for viewing from a distance. Press **F9** or launch with `--tv` to navigate with a controller or keyboard.
- **Accounts and profiles.** Browser approval or password sign-in, profile switching, and PIN unlock. Refresh tokens stay in Secret Service (Linux), Credential Manager (Windows), or Keychain (macOS).
- **Library browsing.** Home shelves in your profile's order, genre and year filters, grid and list views, cross-library search (`Ctrl+K` / `⌘K`), cast and crew pages, watchlists, and episode tracking.
- **Playback.** Server-planned direct play, remuxing, and transcoding through libmpv. Switch versions, quality, audio, and subtitles; scrub with trickplay thumbnails; search and save subtitles back to Silo; skip intros and credits.
- **Watch Parties.** [Host or join a Watch Party](docs/usage.md#watch-parties) with a room code or invitation, vote on suggestions, and watch in sync.
- **Video output.** Up to 4K GPU decode and output on Linux and macOS. HDR10, HLG, and Dolby Vision output in HDR on Wayland compositors that support it, and tone-map elsewhere. Dolby Vision profile 5 requires FFmpeg built with `libplacebo` (bundled in the Nix package and macOS app). Windows and software-rendered setups cap at 1080p SDR.
- **Themes and language.** Follows your server's accent colour by default, with built-in presets, paired light and dark variants, OKLCH sliders, live-reloading TOML theme files (including [matugen](docs/themes.md#colours-from-your-wallpaper-with-matugen) wallpaper sync), and English/German UI. See [docs/themes.md](docs/themes.md).

## Docs

| Doc | Contents |
| --- | --- |
| [User guide](docs/usage.md) | Sign-in, browsing, playback controls, shortcuts, and local files |
| [Themes](docs/themes.md) | Built-in presets, OKLCH seeds, custom TOML files, live reload, and matugen |
| [Contributing](CONTRIBUTING.md) | Nix dev shell, checks, CI, and live smoke tests |
| [Releasing](docs/releasing.md) | Release workflow, `changelog:*` labels, packaging, and signing |
| [Security](SECURITY.md) | Private vulnerability reporting |
| [Architecture](docs/architecture.md) | Workspace map and request flow |
| [AGENTS.md](AGENTS.md) | Build, playback, and UI rules for coding agents |

## License

MIT. See [LICENSE](LICENSE). Windows and macOS release archives bundle `libmpv` under its upstream LGPL/GPL licenses.
