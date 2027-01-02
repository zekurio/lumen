# Lumen architecture

The root [Cargo package](../Cargo.toml) builds the desktop binary. Five private libraries live under `crates/`. Keep the desktop as the place where Rune, the media server and the decoder meet. A change to catalogue queries or playback negotiation can be tested without building the window or linking libmpv.

## Workspace dependencies

| Package | Owns | Direct workspace dependencies |
| --- | --- | --- |
| [lumen-media](../crates/lumen-media/src/lib.rs) | Decoder input, capabilities, tracks, subtitle source and style, timeline arithmetic and language matching | None |
| [lumen-catalog](../crates/lumen-catalog/src/lib.rs) | Items, profiles, artwork references, indices, queries, progress and roll-ups | `lumen-media` |
| [lumen-silo](../crates/lumen-silo/src/lib.rs) | Discovery, authentication, keyring, HTTP, catalogue projection, signed preview manifests and playback sessions | `lumen-catalog`, `lumen-media` |
| [lumen-mpv](../crates/lumen-mpv/src/lib.rs) | Safe libmpv API, render thread, GPU and CPU output, Rune surface integration | `lumen-media` |
| [lumen-updater](../crates/lumen-updater/src/lib.rs) | Channel policy, signed release feeds, download verification and platform installation | None |
| [lumen](../src/main.rs) | Window, configuration, translations, active profile, artwork cache and player workers | All five libraries |

Give shared types a single owner. Keep server JSON and request policy inside Silo. Keep the two adapters independent. Only [the mpv implementation](../crates/lumen-mpv/src/mpv.rs) and its children may use unsafe code. [Its build script](../crates/lumen-mpv/build.rs) handles native library discovery. The [desktop build script](../build.rs) embeds Windows resources.

## Following a request

1. [The backend](../src/backend.rs) supplies the desktop name, version and application ID when connecting. Silo uses those values for headers, capability reporting and keyring scope. The desktop converts branding into Rune colours and translates typed errors.
2. [Profile jobs](../src/app/jobs.rs) deliver worker results to the Rune thread. [Online](../src/app/online.rs) coordinates catalogue requests, retries, search and preview manifests. [The catalogue](../crates/lumen-catalog/src/catalog.rs) maintains its indices when merging records. Use its mutation methods so cached views see changes.
3. [Picture helpers](../src/ui/picture.rs) resolve artwork references through the current profile's [cache](../src/artwork.rs). [Silo](../crates/lumen-silo/src/artwork.rs) resolves addresses and checks disk eligibility. Signed preview sheets stay in memory. Pixel sizing, decoding, hue sampling and fallback drawing belong to the desktop.
4. [Transport](../src/player/transport.rs) supplies renderer capabilities to Silo when starting a session. The server chooses a route. [Plan validation](../crates/lumen-silo/src/playback/plan.rs) produces a granted media input. [The decoder worker](../src/player/decoder.rs) passes it to mpv and converts player time to source positions. Language selection compares canonical codes independently of the window language.
5. [Changing profiles](../src/app.rs) resets jobs, catalogue, artwork and profile UI state. A retiring player can finish stopping its own session. [Its completion](../src/ui/screens/watch/live.rs) may refresh the catalogue or surface an error only if its captured generation still matches the active profile.

## Desktop components

- [Configuration](../src/config.rs) resolves the one folder for settings and themes, and imports old preferences. [Appearance](../src/theme/appearance.rs) owns editable theme choices. [Theme files](../src/theme/file.rs) handle parsing, saving and watching.
- [Update checks](../src/app/updates.rs) have their own worker mailbox. A channel switch discards old results. A profile switch leaves the download alone. The updater has no access to the Silo client or its credentials.
- The [shell](../src/ui/shell.rs) owns notifications. The [watch feature](../src/ui/screens/watch/subtitles.rs) keeps its finder beside the playback snapshot in [Screens](../src/ui/screens.rs). Cloning the snapshot leaves the editable field and pending search in place.
- [Cards](../src/ui/screens/cards.rs) owns shared gestures, poster construction for Home and Detail, and mark selection for all three catalogue pages. A watched flag takes priority over an unplayed count. [Library](../src/ui/screens/library/grid.rs) keeps grid layout, memoization and focus behaviour.
- [Controls](../src/ui/kit/controls.rs) receive presentation values. The avatar takes optional pixels. The slider, overlay handlers and player callbacks are generic over host state. The shell and shelves use the same [margin function](../src/theme.rs). Keep tests in sibling files.

The desktop still owns the kit, which shares fonts, theme roles, artwork drawing and translations with the screens. Extract a kit crate when those dependencies have a small independent interface and another host needs it. Introduce a common server trait when a second adapter makes the shared operations clear.

## Verification

Run commands in `nix develop`. Use a focused test while changing one boundary, then check the workspace.

```sh
cargo test --locked -p lumen-media -p lumen-catalog -p lumen-silo -p lumen-updater
cargo test --locked -p lumen-mpv
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo nextest run --locked --workspace
cargo check --locked --release --workspace
cargo check --locked --release --workspace --tests
```

Member test helpers use dev-dependency features because a dependency does not inherit the caller's `cfg(test)`. See [AGENTS.md](../AGENTS.md#playback-and-profiles) for the GPU check and [CONTRIBUTING.md](../CONTRIBUTING.md#check-a-change) for benchmarks, platform setup and live Silo tests.
