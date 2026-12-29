# Lumen

Rust 2024 desktop client for Silo. Rune draws the UI and libmpv plays media. See the [workspace map](docs/architecture.md) for crate boundaries and request flow.

## Build and test

- Run Cargo and scripts inside `nix develop`. Pass `--locked` to Cargo where supported.
- Run `cargo nextest run --workspace --locked` for tests or `nix flake check` for all checks. Flakes ignore untracked files. See [individual checks and visual tests](CONTRIBUTING.md#check-a-change).
- [Live Silo tests](CONTRIBUTING.md#live-silo-checks) require permission. Run tests that change server data only on a disposable instance.
- Gate test helpers with `#[cfg(test)]` or `#[cfg(any(debug_assertions, test))]`. Release tests lack `debug_assertions`.
- When updating Rune, pin all entries and patches to one revision, run `python3 scripts/check-rune-pins.py --require-rune-manifest` and update `runeHash` in `flake.nix`.

## Playback and profiles

- Keep `/api/v2` requests in `lumen-silo`. Report device capabilities, follow [Silo's playback plan](https://github.com/Silo-Server/silo-server/blob/main/docs/architecture/playback-protocol-v3.md) and report progress in source time, including the offset.
- Keep network and decoder work off the Rune thread. Reset profile state on switch and discard stale worker results.
- Never log credentials, PINs, verification links or signed media URLs. Keep secrets out of preferences.
- Allow unsafe code only in [mpv.rs](crates/lumen-mpv/src/mpv.rs) and its submodules. Give each unsafe block a `SAFETY` comment.
- After renderer changes, run `the_gpu_keeps_every_code_and_draws_upright` on a GPU. It skips without one.

## Rune UI

- Use `Theme` for colours, `theme::tok` for sizes and radii, and `ui::font` for type. Only player controls fade.
- Use `tr` or `trf!`. Match keys and placeholders in [English](assets/lang/en.toml) and [German](assets/lang/de.toml). Never use translated text as an identifier.
- Hover must not change layout or hit targets. Use [`kit::link`](src/ui/kit/link.rs) for clickable words and [`Tile` or `Pose`](src/ui/kit/tile/artwork.rs) for whole cards. Underline only linked words. Grow only the picture. Keep Play and More separate. Use `Pose::Passive` without a destination.
- Use `connection.pressed` for rebindable shortcuts. TV pages must work without a pointer. Set initial focus in `tv::enter` and test focus with `ui::tv::testing::Remote`.
- In scroll views, avoid fades, `.cache()` and `.backdrop_blur()` on containers. Use whole-point row heights and `.growth(tile::settled())`. Measure scrolling [in release mode](src/perf_bench/frames.rs).
- In headless tests, use `rt.update`. Writing to `rt.state` directly skips the rebuild.
