# Contributing to Lumen

Open an [issue](https://github.com/zekurio/lumen/issues/new) to report a bug or propose a change.

## Run from source

Lumen targets `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin` (Apple Silicon macOS) through [flake.nix](flake.nix). Enter the Nix development shell so Cargo, `pkg-config`, libmpv, and the platform libraries are all on hand.

```sh
nix develop
cargo run --locked
```

If you use direnv, run `direnv allow` to load [.envrc](.envrc).

A normal run reads your saved connection and theme files from [Lumen's folder](docs/usage.md#local-files), `~/.config/lumen` on Linux.

For a release build with the desktop entry and icons, run `nix build` and launch `./result/bin/lumen`, or run `nix run .`. Because Nix flakes only see files tracked by git, run `git add` on new files before `nix build` or `nix flake check`.

## Check a change

For quick feedback, keep `nix develop` open and run the tests closest to your edit. For example, these commands exercise saved logins and the sign-in screens with local fixtures. Change the test filter or drop it to run the whole crate.

```sh
cargo nextest run --locked -p lumen-silo http::tests
cargo nextest run --locked -p lumen --bin lumen ui::screens::signin
```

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

`cargo nextest run` (or `cargo test`) starts real libmpv cores, serves test media over loopback, and drives unit tests through a headless `rune::Runtime`. It needs no display, credentials, or external server.

### Visual tests

The [visual tests](src/visual.rs) run with the normal suite. To keep screenshots for review, run this inside `nix develop`:

```sh
LUMEN_VISUAL_DIR=target/visual cargo test --locked --bin lumen visual::
```

Open the PNGs in `target/visual/` to compare the steps of each flow. The Windows CI job keeps its frames in `lumen-visual-windows` for seven days, including frames captured before a test failed.

The tests drive the window with keys and clicks against a sample catalogue and loopback HTTP responses. Rune's CPU renderer draws the frames. It does not check GPU effects or video output. For a new regression, use an element key to locate the affected region and assert what should change or stay the same between frames. Comparing within a run avoids depending on platform font rasterization or native window controls.

### Benchmarks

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
verifies the dev shell and builds the release package. On macOS, `nix flake check`
also builds the standalone app bundle alongside the tests. CI then verifies its
contents and signature. Keep platform-specific packaging in its own directory.
Shared files with conditional code still run on every platform that uses them.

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
- Put test-only helpers behind `#[cfg(test)]` or `#[cfg(any(debug_assertions, test))]` so release builds and `nix build` stay green.

The [architecture guide](docs/architecture.md) maps the workspace dependencies and explains where to add code and tests.
[AGENTS.md](AGENTS.md) summarises project rules and links to Silo's playback protocol.

## Pull requests

Keep commits focused and describe what you tested. Never attach screenshots containing personal server data, tokens, or signed URLs.

Add one `changelog:*` label (`changelog:breaking`, `changelog:feature`, `changelog:bugfix`, `changelog:performance`, `changelog:improvement`, `changelog:documentation`, `changelog:other`, or `changelog:skip`) so generated release notes categorize the pull request cleanly. See [docs/releasing.md](docs/releasing.md) for the release process and [SECURITY.md](SECURITY.md) for reporting vulnerabilities privately.
