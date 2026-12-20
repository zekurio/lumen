<p align="center">
  <img src="assets/logo/lumen-icon-256.png" width="84" height="84" alt="Lumen icon" />
</p>

<h1 align="center">Lumen</h1>

<p align="center">
  Native Linux desktop client for your media server.<br />
  Connects to <a href="https://siloserver.org">Silo</a>. <a href="https://github.com/anomalyco/rune">Rune</a> draws the interface and libmpv plays the video.
</p>

<p align="center">
  <a href="https://github.com/zekurio/lumen/actions/workflows/ci.yml"><img src="https://github.com/zekurio/lumen/actions/workflows/ci.yml/badge.svg" alt="CI status" /></a>
  <a href="https://github.com/zekurio/lumen/releases"><img src="https://img.shields.io/github/v/release/zekurio/lumen?include_prereleases" alt="GitHub release" /></a>
</p>

<p align="center">
  <a href="#get-started">Get started</a> ·
  <a href="#inside-lumen">Inside Lumen</a> ·
  <a href="#themes">Themes</a> ·
  <a href="docs/usage.md">User guide</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="https://github.com/zekurio/lumen/releases">Releases</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/detail-dark.png" />
    <img src="docs/images/detail-light.png" width="900" alt="Lumen series detail page showing Tidewater with artwork, metadata, version summary, and season episodes." />
  </picture>
</p>

## Get started

You need `x86_64` Linux and a [Silo](https://siloserver.org) server supporting the native v2 API and playback protocol v3.

### Linux packages

Download a package from [GitHub Releases](https://github.com/zekurio/lumen/releases):

- **Debian / Ubuntu / Mint / Pop!_OS:** `sudo apt install ./lumen_*_amd64.deb`
- **Fedora:** enable RPM Fusion for `mpv-libs`, then `sudo dnf install ./lumen-*.x86_64.rpm`
- **openSUSE:** `sudo zypper install ./lumen-*.x86_64.rpm`
- **Arch Linux / CachyOS / EndeavourOS:** `sudo pacman -U ./lumen-*.pkg.tar.zst`
- **AppImage (bundles `libmpv`):** `chmod +x lumen-*-x86_64.AppImage && ./lumen-*-x86_64.AppImage`
- **Tarball:** extract `lumen-*-x86_64-linux.tar.gz` and follow `INSTALL.txt` (requires system `libmpv`)

**Windows x86_64 preview.** Run the `-setup.exe` installer to add Lumen to your Start Menu. It installs under `%LOCALAPPDATA%\Programs\Lumen` for the current user. Uninstall through Settings → Apps to remove the program and keep your preferences. For portable use, extract the entire ZIP and run `lumen.exe`. Keep both DLLs beside it. Both editions use the same [settings and cache folders](docs/usage.md#local-files).

Releases also include a macOS Apple Silicon preview. Track remaining platform work in [#1](https://github.com/zekurio/lumen/issues/1) and [#2](https://github.com/zekurio/lumen/issues/2).

### Nix

Run Lumen straight from GitHub:

```sh
nix run github:zekurio/lumen
```

Install the binary and its desktop launcher (`dev.zekurio.Lumen`):

```sh
nix profile add github:zekurio/lumen
```

Pass a server address at launch, or enter it on the start screen:

```sh
nix run github:zekurio/lumen -- --server https://media.example.org
```

## Inside Lumen

<table>
  <tr>
    <td width="50%">
      <img src="docs/images/start.png" alt="Lumen start screen over the seascape illustration" />
    </td>
    <td width="50%">
      <img src="docs/images/watch.png" alt="Lumen video player with chapter ticks and track controls" />
    </td>
  </tr>
  <tr>
    <td align="center"><sub>Connect to your Silo server, approve in the browser, and pick a profile</sub></td>
    <td align="center"><sub>libmpv playback with chapters, trickplay previews, and subtitle search</sub></td>
  </tr>
</table>

- **Silo-driven playback.** Silo picks direct play, remuxing, or transcoding from the device capabilities Lumen reports. Switch quality or audio and subtitle tracks in the player, search configured subtitle providers and save tracks back to Silo, and resume where you left off.
- **Your libraries, your order.** Home follows your profile's section order. Search across every library with **Ctrl+K** (**⌘K** on macOS), filter libraries by genre or year, toggle grid and list views, and switch versions or manage your watchlist from the detail page.
- **Keyboard controls.** Navigate rows with **Shift** and the scroll wheel, press **P** on a focused card to play, **Space** or **K** to pause, **S** to skip intros or credits, and **A** / **C** / **F** for audio, subtitles, and full screen.
- **Saved login.** Refresh tokens stay in Windows Credential Manager, macOS Keychain or Linux Secret Service. Lumen keeps non-secret preferences in `connection.toml`.

The current software video renderer outputs SDR at up to 1920×1080. Higher-resolution files decode and scale down. HDR and Dolby Vision output are not implemented yet.

See the [User guide](docs/usage.md) for sign-in steps, playback controls, local config paths, and the full shortcut table.

## Themes

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/themes-dark.png" />
    <img src="docs/images/themes-light.png" width="900" alt="Lumen Appearance settings with built-in theme presets, OKLCH sliders, and live preview." />
  </picture>
</p>

**Settings → Appearance** follows your server's accent colour by default and ships with seven built-in presets (Weizen, Kornblume, Mohn, Distel, Halm, Nacht, and Hafer). You can also drop TOML files into the themes folder linked from Appearance and Lumen picks up edits within a second. See [docs/themes.md](docs/themes.md) for the format and colour roles.

## Documentation

- [User guide](docs/usage.md) covers sign-in, browsing, playback controls, keyboard shortcuts, and config files.
- [Themes](docs/themes.md) documents the built-in presets, custom TOML files, and `[roles]` overrides.
- [Contributing](CONTRIBUTING.md) explains the Nix dev shell, headless PNG rendering, checks, CI, and live smoke tests.
- [Releasing](docs/releasing.md) describes the release workflow, `changelog:*` PR labels, multi-platform packaging, and signing secrets.
- [Security](SECURITY.md) explains how to report vulnerabilities privately.
- [AGENTS.md](AGENTS.md) maps the codebase and links to upstream Silo playback docs.

## License

Lumen is released under the [MIT License](LICENSE). Bundled third-party `libmpv` libraries in Windows and macOS release archives remain under their own upstream licenses (LGPL/GPL).
