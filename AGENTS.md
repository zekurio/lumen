# AGENTS.md

Developer and agent guide for Lumen, a Rust 2024 desktop media client. The first supported server is [Silo](https://siloserver.org). [Rune](https://github.com/anomalyco/rune) draws the window and libmpv decodes and plays the media.

Lumen connects to a Silo server, browses a profile's catalogue and plays films and episodes. See [What works](#what-works).

## Invariants

- The desktop, media, catalogue and Silo crates forbid unsafe code. [lumen-mpv](crates/lumen-mpv/src/lib.rs) denies it by default. Only [the FFI module](crates/lumen-mpv/src/mpv.rs) and its children opt out. Each unsafe block needs a `SAFETY` comment.
- Lumen talks to Silo through the native API under `/api/v2`, playback first.
- The server decides how media plays. Lumen reports what the device can do and follows the returned plan. See [Silo](#silo).
- Keep network and decoder work off the Rune thread. Reset profile-scoped work when changing profiles. Never log credentials, PINs, verification links or signed media URLs.

## Environment and build

The repository targets `x86_64-linux` through [flake.nix](flake.nix). Run Cargo, scripts and checks inside the Nix dev shell.

```sh
nix develop
```

The dev shell provides:

- The Rust toolchain (`cargo`, `rustc`, `clippy`, `rustfmt`, `cargo-nextest`), `pkg-config`, and `mold` (on Linux, wired as the default linker).
- `xdg-open`, `desktop-file-utils`, and `appstream` on Linux.
- libmpv from `mpv-unwrapped` with an FFmpeg that has the `libplacebo` filter for Dolby Vision profile 5. The filter needs Vulkan. On macOS that is MoltenVK, which Nix's Vulkan loader finds by itself and the app bundle ships. `#[link(name = "mpv")]` in [crates/lumen-mpv/src/mpv.rs](crates/lumen-mpv/src/mpv.rs) links it, and the Nix linker wrapper records its store path in the binary.
- `LD_LIBRARY_PATH` with the libraries Rune and the video renderer load at runtime with `dlopen` (`dbus`, `fontconfig`, `libgbm`, `libGL`, `libx11`, `libxcb`, `libxkbcommon`, `vulkan-loader`, `wayland`).
- `LAVAPIPE_ICD`, the path to Mesa's software Vulkan driver, for rendering without a GPU or display.

Build conventions:

- Pass `--locked` to Cargo commands. Override parallelism with `-j` only on low-RAM machines.
- `Cargo.toml` pins `rune` and `rune-kit` (plus any `[patch.crates-io]` entries Rune requires) to one git revision. To bump Rune, update the revision on all Rune entries, run `python3 scripts/check-rune-pins.py --require-rune-manifest` to confirm Rune's root `Cargo.toml` patch list matches, then update `runeHash` in [flake.nix](flake.nix). `nix build` prints the expected hash when the old one no longer matches.
- [The mpv build script](crates/lumen-mpv/build.rs) lets non-Nix builds locate `libmpv` via `LUMEN_MPV_LIB_DIR` (or Homebrew prefixes on macOS).
- [flake.nix](flake.nix) uses [Crane](https://crane.dev) to cache dependency compilation separately from `src/`, and builds from `Cargo.toml`, `Cargo.lock`, `build.rs`, `src`, `crates`, `assets` and `packaging`. A flake sees only the files git tracks, so `git add` a new file before `nix build` or `nix flake check`.
- `[profile.dev]` sets `debug = 0` to keep debug builds small.

`nix build` produces the release package with a desktop launcher and the app icon. `nix run .` starts it.

## Module map

See the [workspace boundaries](docs/architecture.md) for dependency direction and ownership. [config.rs](src/config.rs) resolves the one folder for settings and themes, and imports preferences. Put new files the user would want to keep there through `app_dir`. Files Lumen can fetch again go to the system's cache folder, as in [artwork.rs](src/artwork.rs). [appearance.rs](src/theme/appearance.rs) owns theme selection.

| File | Responsibility |
| --- | --- |
| [src/main.rs](src/main.rs) | Entry point, the app ID `dev.zekurio.Lumen`, the window and title bar, and the headless `rune::Runtime` tests. |
| [src/app.rs](src/app.rs) | `State` holds the appearance, the server, the session, the catalogue and the route with its history. `poll` and `on_key` run between frames. |
| [src/app/](src/app/) | [connection.rs](src/app/connection.rs) persists non-secret preferences. [keys.rs](src/app/keys.rs) lists the shortcuts and where each works. Ask it with `connection.pressed` instead of comparing a key a viewer can change, and give a controller’s button a `PAD_` key. [jobs.rs](src/app/jobs.rs) returns worker results to Rune. [online.rs](src/app/online.rs) loads pages, searches, handles catalogue changes and manages retries. [curation.rs](src/app/curation.rs) asks what the account may administer and follows metadata refreshes. [requests.rs](src/app/requests.rs) holds media requests and the titles to discover, and [standing.rs](src/app/requests/standing.rs) turns them into the states and actions the pages show. |
| [src/backend.rs](src/backend.rs) | The saved server type, application identity, discovery, localized errors and re-exports of the Silo API. Views use this module. The Silo implementation owns the wire protocol. |
| [crates/lumen-silo/src/lib.rs](crates/lumen-silo/src/lib.rs) | Native API client. [http.rs](crates/lumen-silo/src/http.rs) handles requests, refresh and keyring access. [auth.rs](crates/lumen-silo/src/auth.rs) handles server discovery, device and password sign-in and profile PINs. |
| [crates/lumen-silo/src/catalog.rs](crates/lumen-silo/src/catalog.rs) | Catalogue projections, details, episodes, playback metadata and writes. [home.rs](crates/lumen-silo/src/catalog/home.rs) reads the profile’s layout and fills the remaining rows after the first page. [artwork.rs](src/artwork.rs) loads images into a bounded per-profile cache. [notifications.rs](crates/lumen-silo/src/notifications.rs) backs the inbox. |
| [crates/lumen-silo/src/requests.rs](crates/lumen-silo/src/requests.rs) | Media requests: discovery, title details, creating, withdrawing and following requests. Titles come from TMDB and stay out of the catalogue. |
| [crates/lumen-silo/src/playback.rs](crates/lumen-silo/src/playback.rs) | Start, replan, report progress and stop. [capabilities.rs](crates/lumen-silo/src/playback/capabilities.rs) describes the device. [plan.rs](crates/lumen-silo/src/playback/plan.rs) checks decisions and maps player time to source time. |
| [crates/lumen-silo/src/trickplay.rs](crates/lumen-silo/src/trickplay.rs) | Signed preview sheets and thumbnail coordinates. [subtitles.rs](crates/lumen-silo/src/subtitles.rs) queries configured subtitle providers and saves a viewer's selection. |
| [src/player.rs](src/player.rs) | [transport.rs](src/player/transport.rs) owns a Silo session and [decoder.rs](src/player/decoder.rs) drives libmpv. [live.rs](src/ui/screens/watch/live.rs) joins the controls to both workers. [remote.rs](src/ui/screens/watch/remote.rs) is the player in TV mode, with its keys, focus, scrubbing and sheets. |
| [crates/lumen-mpv/src/mpv.rs](crates/lumen-mpv/src/mpv.rs) | Safe wrapper around libmpv. One core owns its renderer, which stops before the core is destroyed. [render.rs](crates/lumen-mpv/src/mpv/render.rs) is the thread that publishes frames to a Rune `NativeSurface`. [gpu.rs](crates/lumen-mpv/src/mpv/gpu.rs) draws them with OpenGL, into dmabufs on [Linux](crates/lumen-mpv/src/mpv/gpu/linux.rs) and IOSurfaces on [macOS](crates/lumen-mpv/src/mpv/gpu/macos.rs). `prepare_process` sets what glibc and Rune only read when the process starts. |
| [lumen-media](crates/lumen-media/src/lib.rs) | Media input, track types, language matching, capabilities and timeline conversions shared by the adapters. |
| [lumen-catalog](crates/lumen-catalog/src/lib.rs) | Plain data, artwork references and [indexed queries](crates/lumen-catalog/src/catalog.rs). |
| [src/model.rs](src/model.rs) | Desktop presentation. [format.rs](src/model/format.rs) writes runtimes and episode labels. |
| [src/video_bench.rs](src/video_bench.rs) | Plays one video in an otherwise empty window and prints how it goes. Debug builds and tests only. See [Video output](#video-output). |
| [src/theme.rs](src/theme.rs) | Turns a theme's four seeds into every colour role in OKLCH, for dark and light. Holds the presets and the `tok` tokens for spacing, radius, sizes and motion. [file.rs](src/theme/file.rs) reads theme files and saves the Appearance settings. |
| [src/i18n.rs](src/i18n.rs) | The window's language. `tr` and `trf!` look up a text by its key in the lists in [assets/lang/](assets/lang). |
| [src/ui.rs](src/ui.rs) | The window's view. It resolves the theme once a frame and hands it to the page the route names. |
| [src/ui/shell.rs](src/ui/shell.rs) | The header, which is the navigation and the title bar in one 56 point row, with search and the page's overlays. [sidebar.rs](src/ui/shell/sidebar.rs) takes its place in TV mode. |
| [src/ui/kit.rs](src/ui/kit.rs) | The components: buttons, badges, progress, controls, overlays, tiles and the player bars. |
| [src/ui/screens.rs](src/ui/screens.rs) | One module per page: `start`, `signin`, `home`, `library`, `detail`, `watch`, `settings`, [requests](src/ui/screens/requests.rs), and `search` and `inbox` for a television. |
| [src/ui/tv.rs](src/ui/tv.rs) | TV mode: where the remote goes when a page opens or closes, and the zoom. [keyboard.rs](src/ui/tv/keyboard.rs) is the on-screen keyboard. [kit/tv.rs](src/ui/kit/tv.rs) has the sheets and lines a television shows instead of menus. See [TV mode](#tv-mode). |
| [src/ui/font.rs](src/ui/font.rs), [icons.rs](src/ui/icons.rs) | The type roles with their variants, and the icon set. |
| [src/ui/picture.rs](src/ui/picture.rs), [art.rs](src/ui/art.rs) | Remote artwork, seeded fallback pictures, scrims and film grain. |
| [assets/](assets) | Sofia Sans in three widths, language lists, the app icon, and the matugen template. The binary embeds the fonts, translations, and the 256 pixel icon. [center-fonts.py](scripts/center-fonts.py) moves the fonts' baseline so that a centred line has its capitals in the middle. Run it after replacing one, and do not nudge text in a view. |

`design/` holds the design boards the interface follows. `design/kit.css` is the spec the components cite. Git ignores the folder, so a fresh clone does not have it.

## What works

- **Connection.** Enter the address on the opening screen and press **Connect**, or launch `lumen --server https://media.example.org`. Silo supplies branding and sign-in options. Password and browser device approval lead to profile selection and PIN verification. Lumen saves refresh tokens through Secret Service on Linux. If the keyring is unavailable, the login lasts for the current run.
- **Local state.** `connection.toml` next to `appearance.toml` holds the last server and backend, device ID, sign-out flag and playback preferences. Never put secrets in these files. The first desktop launch imports preferences from the previous configuration folder. Keep the keyring lookup scoped to the adapter and the exact saved server address.
- **Catalogue.** Home, libraries, search, seasons, episodes, cast and crew, similar titles, notifications and artwork use the signed-in profile. The desktop header leads to all films and all series and never lists the libraries that hold them. `lumen_catalog::Span` is such a list, and the Library filter on its page picks a part of it. `library::toolbar::CHOICES` lists the filters that pick a value, for the desktop and for a television. The rating is a range, a slider in the desktop’s panel and a list on a television. Audio and subtitle languages are not on a card, so the server picks those titles and `Filter::list` names the list. On the desktop they are all in the panel under the Filter button, [filters.rs](src/ui/screens/library/filters.rs), and the bar shows only those that are set. The bar is one line on every page, so nothing under it moves. The main surface of a poster or Continue Watching card opens details. Playback has a separate target. List membership, watched state and playback progress are written to Silo.
- **Requests.** Shown only when `/requests/status` says the profile may ask. Discover, one row or brand in full, the account’s requests and a title’s page all read `app::requests`. Change what is on screen only when the server has answered a write. A write whose answer was lost is looked up and never sent again.
- **Playback.** libmpv plays direct, remuxed and transcoded video. Track and quality changes and seeks outside the plan's window go back to Silo. Report source positions including the timeline offset. The seek bar shows previews when Silo provides them. A video stays paused until its first picture is on screen, since preparing that one takes longer than a frame lasts. Picture-in-picture is not implemented.
- **Video output.** On Linux and macOS the GPU decodes and draws video up to 4096×2304. HDR10, HLG and Dolby Vision become BT.2020 PQ. Rune switches a Wayland window to HDR while it shows them and tone-maps them for other displays. On macOS it always tone-maps them, because `App::wide_color` would change the whole window. Rune takes no 10-bit RGB surface there, so HDR frames are half floats and SDR frames 8-bit. Dolby Vision plays from its HDR10 or HLG base picture. Profiles 5 and 10 go through FFmpeg's `libplacebo` filter, and without it Lumen asks Silo for another route. On macOS the filter needs a copy of every decoded frame, which drops frames for the first second or two of profile 5 in 4K at 60 fps on an M5. 30 fps is fine. Lumen tells Silo it accepts HDR files only when the GPU renderer works. Without one, and on Windows, the CPU draws SDR, capped at 1920×1080.
- **Subtitles.** Only show provider search when Silo reports it available. Downloads are non-retryable, including on an authentication challenge. Resolve stored tracks by `stored_subtitle_id` in the active plan before passing their current indices to Silo.

## Themes

A theme is four seeds: the accent, the hue the greys lean towards, how much of that hue they carry, and how dark the window is. `theme::derive` turns them into every role. The default theme, Server, takes the server's accent colour and falls back to Weizen without one.

- Theme files are TOML in the `themes` folder of `config::app_dir`. The head of [src/theme/file.rs](src/theme/file.rs) documents the format and [docs/themes.md](docs/themes.md) the setup. `Watch` looks at the folder twice a second from its own thread and reads it once a change has settled, since matugen empties a file before writing it.
- A theme the user did not edit always comes from its file, also at start. Only edits made with the sliders come from the copy in `appearance.toml`.
- [assets/themes/matugen.toml](assets/themes/matugen.toml) is the matugen template. A test fills it in and parses it.
- The Appearance settings save to `appearance.toml` next to that folder.
- A hero, the header over it and Home's first shelf take their colours from `Theme::hero`. In a dark theme that is the night palette. In a light theme it is the page's own, so the picture fades into the page and the words on it are dark. Pass `.on_art(t.dark)` to the kit's controls there. Tiles, the player and sign-in stay night in every theme.
- Views take colours from the `Theme` they are handed, sizes from `theme::tok` and type from a role in `ui::font`. Do not write a colour, a radius or a `TextStyle` into a view. A test in [font.rs](src/ui/font.rs) fails when one does the last.
- What you press is round, what you look at is square. A badge, a label or a count on a picture is square. A disc on a picture holds only an icon.
- The current place has a filled pill in the header, the settings and the TV sidebar.
- Words never fade. Rune fades everything that comes or goes, so [ui.rs](src/ui.rs) turns that off for the whole window with `instant_changes`. What should move, such as a selection pill, a switch, a sheet or a toast, asks for it with `animated_changes` and slides. Only the player's controls fade. Give what an animated element holds `instant_changes` again.
- On macOS the window's top left corner belongs to the traffic lights. Do not put the logo beside them, also not in TV mode.

## Translations

Every text lives in a list per language: `assets/lang/en.toml` and `assets/lang/de.toml`. Both use the same keys, grouped by page. The code only names the key. A text missing from a list shows in English.

- `tr("player.skip_intro")` gives a text, and `trf!("item.season", number = n)` fills in its `{number}`. Wrap a key in a constant in `later("…")` and call `tr` where the text is shown.
- Add a new key to every list in the same change. The tests in [src/i18n.rs](src/i18n.rs) fail when the code names a key that `en.toml` lacks, when nothing uses a key, or when the lists differ in keys or placeholders.
- Use `common` only when the word means the same everywhere. Give a text its own key when another language could need a different word.
- `[silo]` in the other lists translates what the server sends in English: crew jobs and the keys of its home rows.
- Never compare against translated text or build an element key, a saved value or a wire value from it.
- Say each thing once. A title, a label or a button that already says it needs no sentence beside it. Most settings need no help line. One that has to stay is a few words.
- Only write what applies where it shows. The desktop does not mention remotes or controllers, and a television no mouse. Do not write a shortcut into a text, since it can be changed.
- Keep the German short and casual, with "du". Say it the way you would to a friend.
- To add a language, add its list and one entry to `LANGUAGES`. The choice saves as `language` in `connection.toml`.

## TV mode

`State::tv_mode()` and `Theme::tv` say that the window is read from across a room and driven by a remote. The canvas is 1024 by 576 points, zoomed to the window. The rail takes 64 points and a page gets the other 960.

- The sidebar has the profile, Search, Movies, Shows, Favourites and Requests, and Settings at the bottom. Nothing else goes there. The watchlist and notifications are under the profile, and other libraries behind the Libraries button on a library's page. Open a page from the sidebar with `State::go_section`, so that Back leads to Home.
- Take the page margin from `Theme::margin`, which is 48 points on a television. Start a page at `tv::TOP` with a `tv::page_title` in a row `tv::HEAD` tall, and its content `tv::BELOW` that. Put `tv::BUTTONS` between buttons.
- A button at the end of a page's head goes through `ui::tv::corner`, which says where Left and Down lead.
- Everything must work with the arrows, Enter, Back and the menu key. Nothing may need a pointer, hover, a tooltip or a scroll wheel.
- No menus, popovers or segmented controls. `Menu` becomes a sheet by itself. Build other choices with `tv::sheet` and `tv::Line`, page settings with `tv::Line`, and long texts with `tv::reader`.
- A page that differs a lot from the desktop's has a module of its own, `tv.rs` or `television.rs`, next to it.
- A text field brings its keyboard along. `TextField::action` names the last key, and `keyboard::arrive` opens the keyboard with the page.
- Keep the focus on an element that stays. When a button’s meaning changes, change its words and keep its key. When it goes away, say where the focus goes.
- Rune’s focus group keeps an arrow at its ends, and outside one an arrow goes to whatever is drawn nearest, also in another row. Wrap a row with `tv::edge` so that Left leads to the sidebar, and give `Shelf` its tile’s `size` so that it follows the remote.
- Rune only finds elements that are built. In a virtual grid, compute the target with `tile::step`, scroll to it and use `focus_when_shown`.
- `tv::enter` decides where the remote starts on each page. Add a rule for a new route.
- `ui::tv::testing::Remote` is a television without a screen. Press keys and check `focus()`, since a page can look right and still lose the remote.

## Verification

Run all checks with `nix flake check` (which runs `fmt`, `clippy --all-targets`, `cargo-nextest`, `check-rune-pins.py`, Linux metadata validation, and the release package build against shared Crane dependency artifacts), or run individual checks inside `nix develop`:

```sh
python3 scripts/check-rune-pins.py --require-rune-manifest
cargo fmt --all --check
cargo nextest run --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo check --release --workspace --locked
cargo check --release --tests --workspace --locked
nix flake check
```

Keep test-only helpers behind `#[cfg(test)]` or `#[cfg(any(debug_assertions, test))]`. A plain `cfg(debug_assertions)` on something a test uses compiles in every debug check and then breaks release tests and `nix flake check`.

`cargo test` starts real libmpv cores, serves test media on loopback and drives the pages through a headless `rune::Runtime`. It needs no display, credentials or external server.

To change state in a test, use `rt.update`. A direct write to `rt.state` does not rebuild the view.

### Scrolling performance

Rune scrolls a page by moving what it already painted, at a cost that hardly depends on the page. One wrong element inside the page turns that off for the whole page, and every frame paints several thousand nodes again. Inside anything that scrolls:

- Do not fade, `.cache()` or `.backdrop_blur()` an element that has children. Each draws to a layer of its own. Show hover controls with `tile::on_hover`, which does not fade, and fade only leaves.
- Give a `virtual_rows` list `.growth(tile::settled())`, and give its rows heights in whole points. `Shape::height` rounds for this reason.
- Do not mount or unmount parts of the header while the page moves. Something fading out anywhere in the window has the same effect, so `bar::header` keeps its grounds and changes their opacity, and a detail page keeps its pinned strip. The grounds follow the scroll offset through `Live` values, which rebuild nothing.
- Draw remote pictures through `Picture`, which decodes a card at the size the display shows.
- Give a row that scrolls sideways `.growth(tile::settled())`, as `Shelf` does. Without it the row paints only a sliver past its edge and repaints every few frames as it enters the page.
- Let the parts of a tile that change on hover follow the tile's own `hover_motion`. Rune checks every element that has a `group_motion` of its own in every frame, on screen or not.
- Put pictures on whole points: size a row of tiles with `tile::Lane`, and round any height above them. The artwork of a tile draws without Rune's pixel snapping, which would shift it as it grows under the pointer.
- Aim every poster at `tile::poster_target`, so posters are the same size on every page and don't shrink in a wider window.
- Keep the elements in a tile few, since a full repaint walks all of them. A button that is only an icon is one element when the icon carries the margin, as `icons::PLAY_44` does.

Two benchmarks check this. They need a release build, because debug builds paint everything again to verify it.

```sh
# CPU time for a scrolled frame, without a window. LUMEN_BENCH_PAGE is home, library or detail.
LUMEN_BENCH_PAGE=home cargo test --release --locked perf_bench::frames -- --ignored --nocapture
```

[scripts/bench-live.py](scripts/bench-live.py) scrolls a real window in a headless Sway on the GPU and reports frame pacing, CPU time, RAM and GPU memory. Its head has the commands. `nodes per frame: painted` in the first should stay in the low hundreds.

### Video output

`perf_bench::live::video` opens a real window, plays the http address in `LUMEN_BENCH_VIDEO` and prints the frames drawn and dropped, the decoder in use and the format Rune received. Set `LUMEN_BENCH_DV` to the Dolby Vision profile of the file, and `LUMEN_BENCH_BUSY=1` to pause, seek and reopen it as it plays. Run it in a headless Sway, as `bench-live.py` does. macOS opens windows only on the main thread, which tests do not get, so there a debug build does the same when `LUMEN_BENCH_VIDEO` is set. Build it with optimisations to measure CPU time, and set `LUMEN_BENCH_CPU=1` to compare the CPU renderer:

```sh
cargo build --release --locked --config 'profile.release.package.lumen.debug-assertions=true'
LUMEN_BENCH_VIDEO=http://127.0.0.1:8000/film.mp4 target/release/lumen
```

With `--features devtools`, a debug build also takes `--snap` along with `LUMEN_BENCH_VIDEO`. It draws the picture at `LUMEN_BENCH_START` seconds as Rune shows it, without a window.

`the_gpu_keeps_every_code_and_draws_upright` in [render.rs](crates/lumen-mpv/src/mpv/render.rs) checks the drawn colours and skips itself without a GPU, so run the tests on a machine with one after changing the renderer.

### Optional Silo integration checks

[smoke.rs](src/silo/smoke.rs) has two separate opt-in paths. For a live browser check, use a server where you have permission to approve a temporary device and play a movie.

```sh
pairing_dir=$(mktemp -d)
LUMEN_TEST_SERVER=https://media.example.org LUMEN_PAIRING_FILE="$pairing_dir/approval" \
  cargo test --locked -j 1 browser_playback -- --ignored --nocapture
rmdir "$pairing_dir"
```

While the test runs, open the verification link in the new private file, compare the code and approve in the browser. The test removes the file, uses an unlocked profile, loads the catalogue and art, decodes a short muted sample, stops and signs out. It requests client-side progress persistence to leave the server's resume point alone.

Run the other checks **only on a disposable instance**. They create and delete a PIN profile, change watchlists, favourites and watched state, and save progress. Supply `LUMEN_TEST_SERVER`, `LUMEN_TEST_USER` and `LUMEN_TEST_PASSWORD` through the test environment.

```sh
cargo test --locked -j 1 silo::smoke:: -- --ignored --skip browser_playback --test-threads=1
```

The test account needs password login, device pairing, an unlocked primary profile and permission to manage profiles. Provide a movie longer than 30 seconds with artwork, two audio tracks, sidecar and embedded subtitles with cues at 8 and 10 seconds, and a series with at least two episodes. Enable progressive remuxing and at least one HLS transcode quality.

## Headless rendering

A debug build built with `--features devtools` accepts Rune's headless tooling flags (`--snap`, `--tree`, `--script`, `--strip`, `--video`) without opening a window, using the real renderer and layout engine on a virtual clock. Set `VK_DRIVER_FILES="$LAVAPIPE_ICD"` to use Mesa's software Vulkan over SSH or in CI.

The default and release builds omit `devtools` and ignore these flags. Debug builds also read `LUMEN_THEME`, `LUMEN_MODE` (`dark`, `light`, or `system`), and `LUMEN_LANG` (such as `de`). Give an element a `.key("name")` when a test or script needs to find it.

## Rune

Look up method names before guessing. Cargo checks Rune out under `~/.cargo/git/checkouts/rune-*/<rev>/`, and `docs/api-index.md` in that checkout indexes every public `El`, `Cx`, `Tx`, `App` and `AppSpec` method. `crates/rune/README.md` covers layout rules, key routing and headless tooling. `examples/video-tiles` shows `NativeSurface`, the element that will show libmpv's frames.

## Silo

Upstream is [Silo-Server/silo-server](https://github.com/Silo-Server/silo-server). Paths below are in that repository.

- A running server documents itself. `/api/v2/docs` is a Swagger UI and `/api/v2/openapi.json` is the OpenAPI document. `/api/v1/health` answers without a login.
- `docs/playback-api.md` lists the operations under `/api/v2/playback`: capabilities, start, progress, stop, replan, route events and the bandwidth probe. Each one needs an authenticated account and an active profile.
- `docs/architecture/playback-protocol-v3.md` is the normative contract for how the server picks a route. It says a client can implement playback from that document and the JSON Schemas under `docs/design/schemas/playback-v3/` alone. `POST /api/v2/playback/start` returns 201 for every decision, including a refusal to play.
- `docs/architecture/playback-lifecycle.md` describes when a session starts, pauses, resumes and ends. `docs/auth-api.md` covers sign-in.
- The test instance is `https://media.zekurio.me`. It tracks upstream `main` closely. Never commit a session token or API key for it.
