# Contributing to Lumen

Open an [issue](https://github.com/zekurio/lumen/issues/new) to report a bug or propose a change.

## Run from source

Lumen targets `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin` (Apple Silicon macOS) through [flake.nix](flake.nix). Enter the Nix development shell so Cargo, `pkg-config`, libmpv, and the platform libraries are all on hand.

```sh
nix develop
cargo run --locked
```

If you use direnv, run `direnv allow` to load [.envrc](.envrc).

A normal run reads your saved connection and theme files from [Lumen's folder](docs/usage.md#local-files), `~/.config/lumen` on Linux. To inspect UI layouts without connecting to a server or touching your saved config, use the headless debug scenes below (`--scene`).

For a release build with the desktop entry and icons, run `nix build` and launch `./result/bin/lumen`, or run `nix run .`. Because Nix flakes only see files tracked by git, run `git add` on new files before `nix build` or `nix flake check`.

## Render without a display

Debug builds render any screen to PNG without opening a window. They use the real Rune renderer and layout engine on a virtual clock and ignore your saved config. Set `VK_DRIVER_FILES` to Mesa's software Vulkan driver so renders work over SSH and in CI.

```sh
cargo build --locked --features devtools
export VK_DRIVER_FILES="$LAVAPIPE_ICD"
target/debug/lumen --list-scenes
target/debug/lumen --scene home --snap /tmp/home.png
LUMEN_THEME=Kornblume LUMEN_MODE=light target/debug/lumen --scene detail --snap /tmp/detail.png
LUMEN_LANG=de target/debug/lumen --scene detail --snap /tmp/detail-de.png
```

Release builds from `nix build` omit `devtools` and open a normal window, so build with `--features devtools` and use `target/debug/lumen` for headless captures.

The screenshots in `docs/images/` come from the debug binary at 2× scale (`1200x720`, or `1200x770` for `settings`), downscaled to 1600 px wide with ImageMagick:

```sh
VK_DRIVER_FILES="$LAVAPIPE_ICD" LUMEN_MODE=dark target/debug/lumen --size 1200x720 --snap /tmp/start.png
VK_DRIVER_FILES="$LAVAPIPE_ICD" LUMEN_MODE=dark target/debug/lumen --scene home --size 1200x720 --snap /tmp/home.png
VK_DRIVER_FILES="$LAVAPIPE_ICD" LUMEN_MODE=dark target/debug/lumen --scene watch --size 1200x720 --snap /tmp/watch.png
VK_DRIVER_FILES="$LAVAPIPE_ICD" LUMEN_MODE=dark target/debug/lumen --scene detail --size 1200x720 --snap /tmp/detail-dark.png
VK_DRIVER_FILES="$LAVAPIPE_ICD" LUMEN_MODE=light target/debug/lumen --scene detail --size 1200x720 --snap /tmp/detail-light.png
VK_DRIVER_FILES="$LAVAPIPE_ICD" LUMEN_MODE=dark target/debug/lumen --scene settings --size 1200x770 --snap /tmp/themes-dark.png
VK_DRIVER_FILES="$LAVAPIPE_ICD" LUMEN_MODE=light target/debug/lumen --scene settings --size 1200x770 --snap /tmp/themes-light.png
```

## Check a change

Run `nix flake check` to execute the full CI check suite (`fmt`, `clippy --all-targets`, `cargo-nextest`, `check-rune-pins.py`, Linux metadata validation, and release packages), or run checks individually inside `nix develop`:

```sh
python3 scripts/check-rune-pins.py
cargo fmt --all --check
cargo nextest run --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo check --release --workspace --locked
cargo check --release --tests --workspace --locked
nix flake check
```

`cargo nextest run` (or `cargo test`) starts real libmpv cores, serves test media over loopback, and drives every page through a headless `rune::Runtime`. It needs no display, credentials, or external server.

To verify every registered scene at both 1280×720 and the minimum 640×360 window size, run `tests/render.sh` (pass a directory if you want to keep the PNGs) or `nix build .#renders`.

To run the release performance benchmark suite (scrolling, navigation, layout, and artwork cache timings):

```sh
cargo test --release --locked perf_bench::run_all -- --ignored --nocapture
```

### Continuous integration

On pull requests and pushes to `main`, [checks](.github/workflows/ci.yml) uses
[scripts/ci-jobs.py](scripts/ci-jobs.py) to select jobs. A change spanning
multiple platforms runs the union of their checks. Manual dispatch runs all jobs.

| Changed files | Jobs |
| --- | --- |
| Shared Rust, `build.rs`, shared assets | Windows, Linux packaging, Linux and macOS Nix |
| Cargo manifest or lockfile | All builds and dependency audit |
| Windows packaging, scripts, installer tests or ICO | Windows |
| `packaging/macos/` or the 1024 px icon | macOS Nix |
| Linux desktop or AppStream metadata | Linux packaging and Linux Nix |
| Linux packaging scripts or nfpm config | Linux packaging |
| Shared flake, Rune pin checker or Nix workflow | Linux and macOS Nix |

The [Nix workflow](.github/workflows/nix.yml) checks the runner's native system,
verifies the dev shell and builds the release package. On macOS it also checks
the standalone app bundle. Keep platform-specific packaging in its own directory.
Shared files with conditional code still run on every platform that uses them.

The [render workflow](.github/workflows/render.yml) runs the Lavapipe scene suite
on relevant pushes to `main`, weekly and on manual dispatch.

### Building outside Nix (Windows and macOS)

Linux via Nix is the primary development environment. For Windows and macOS builds:

- **macOS:** install `mpv` with Homebrew (`brew install mpv`). `build.rs` searches `$HOMEBREW_PREFIX/lib`, `/opt/homebrew/lib`, and `/usr/local/lib`, or you can point `LUMEN_MPV_LIB_DIR` at a custom prefix.
- **Windows:** run `scripts\fetch-libmpv-windows.ps1 -OutDir target\libmpv` (downloads `libmpv-2.dll`, `vulkan-1.dll`, and generates `mpv.lib`), then set `LUMEN_MPV_LIB_DIR` to that directory and add it to `PATH` before running Cargo. PowerShell 7 (`pwsh`) is recommended.

See [#1](https://github.com/zekurio/lumen/issues/1) (Windows) and [#2](https://github.com/zekurio/lumen/issues/2) (macOS) for remaining platform gaps.

### Live Silo checks

[src/silo/smoke.rs](src/silo/smoke.rs) contains opt-in integration tests against a real Silo server.

For a read-only browser approval and playback check:

```sh
pairing_dir=$(mktemp -d)
LUMEN_TEST_SERVER=https://media.example.org LUMEN_PAIRING_FILE="$pairing_dir/approval" \
  cargo test --locked -j 1 browser_playback -- --ignored --nocapture
rmdir "$pairing_dir"
```

Open the verification link written to `$pairing_dir/approval`, confirm the code in your browser, and let the test finish and sign out.

Run the remaining smoke tests only against a disposable server, since they create and delete a PIN profile and modify watchlists, favourites, watched state, and progress:

```sh
LUMEN_TEST_SERVER=https://media.example.org \
LUMEN_TEST_USER=test \
LUMEN_TEST_PASSWORD=secret \
  cargo test --locked -j 1 silo::smoke:: -- --ignored --skip browser_playback --test-threads=1
```

## Code rules

- The desktop, media, catalogue and Silo crates forbid unsafe code. [lumen-mpv](crates/lumen-mpv/src/lib.rs) denies it by default. Only [the FFI module](crates/lumen-mpv/src/mpv.rs) and its children opt out. Each unsafe block needs a `SAFETY` comment.
- Keep network and decoder work off the Rune UI thread, and reset profile-scoped state on profile switches.
- Views read colours from `Theme` and spacing or radii from `theme::tok`. Do not hardcode colours or radii in a view.
- Never log passwords, PINs, refresh tokens, verification links, or signed media URLs.
- Put debug scenes and galleries behind `#[cfg(any(debug_assertions, test))]` so release builds and `nix build` stay green.

[AGENTS.md](AGENTS.md) maps the current modules and points to the upstream Silo playback protocol docs.
The [architecture guide](docs/architecture.md) maps the workspace dependencies and explains where to add code and tests.

## Pull requests

Keep commits focused and describe what you tested. For UI changes, attach headless screenshots rendered from a debug `--scene` rather than personal server data.

Add one `changelog:*` label (`changelog:breaking`, `changelog:feature`, `changelog:bugfix`, `changelog:performance`, `changelog:improvement`, `changelog:documentation`, `changelog:other`, or `changelog:skip`) so generated release notes categorize the pull request cleanly. See [docs/releasing.md](docs/releasing.md) for the release process and [SECURITY.md](SECURITY.md) for reporting vulnerabilities privately.
