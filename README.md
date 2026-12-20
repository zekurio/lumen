# Lumen

Browse films and series from your own media server, pick up an episode from Continue Watching, or search across libraries with **Ctrl+K**. Lumen currently connects to [Silo](https://siloserver.org). [Rune](https://github.com/anomalyco/rune) draws the interface and libmpv plays the video.

## Run it

You need x86_64 Linux with Nix flakes enabled and a Silo server that supports the native v2 API and playback protocol v3.

```sh
nix run .
```

To install Lumen and its desktop launcher (`dev.zekurio.Lumen`), run:

```sh
nix profile add .
```

Enter your Silo server address and press **Connect** or **Enter**. You can also pass the address at launch:

```sh
nix run . -- --server https://media.example.org
```

Use the sign-in method your server offers. For browser sign-in, compare the eight digits shown in Lumen with the ones on the approval page, or enter the code on another signed-in device. After approval, choose your profile and enter its PIN if prompted.

Lumen stores a refresh token in the desktop keyring through Secret Service. If the keyring is unavailable, you can still watch and sign in again next time. **Sign out** removes the saved login. The server type, address, device ID, sign-out state and playback preferences live in `$XDG_CONFIG_HOME/lumen/connection.toml` (normally `~/.config/lumen/connection.toml`). Passwords, PINs and tokens never go in that file.

## Watching

Home follows your profile's section order. Scroll vertically anywhere on the page, including over a row. Use a horizontal gesture, **Shift** and the scroll wheel, or the row arrows to browse sideways. Inside a library, filter by genre or year, change the sort order, or switch between grid and list views.

Select a poster or a Continue Watching card to open details, or use the round play button over the artwork to start immediately. With a card focused, **Enter** opens details, **P** starts playback and **Shift+F10** opens the same actions as a right-click.

On a detail page, manage watchlist, favourite and watched state, switch versions with **Change version**, and browse seasons and episodes horizontally. The episode row opens near your current episode. Cast, crew and similar titles appear when the server provides them. While you scroll, the title and **Play** or **Resume** stay pinned below the header. Select the title to jump back to the top, or use the back arrow, **Alt+Left** or **Escape** to return to the previous page.

Silo decides between direct play, remuxing and transcoding. Open **Video quality** in the lower player controls to see the active route and pick a quality. On a narrow window, look under **More controls**.

Use **Space** (or **K**) to pause, **Left/Right** to jump ten seconds, **A** to choose audio, **C** for subtitles, **S** to skip an intro or credits, and **F** for full screen. **Escape** closes an open menu, leaves full screen or returns to the previous page. **Settings → Shortcuts** lists the rest, and Settings also covers default languages, audio output, subtitle size, intro skipping and automatic next-episode playback.

Hover over the seek bar to see a thumbnail when Silo has generated previews for that version. If your server has a subtitle provider configured, open **Subtitles → Search for subtitles** and enter a language code such as `en`, `de` or `pt-BR`. **Save & use** stores the track on Silo for that version and selects it for your session.

Lumen reports progress and the final position to Silo. It reconnects after a stream interruption and asks the server for another route if decoding fails. The software renderer outputs SDR video at up to 1920×1080. Higher-resolution sources decode and scale down. HDR and Dolby Vision output are not supported yet.

## Development

Enter the dev shell and run with Cargo:

```sh
nix develop
cargo run --locked -j 1
```

If you use direnv, put `use flake .` in `.envrc` and run `direnv allow`.

Use `--demo` to run the interface offline with sample data and simulated playback:

```sh
cargo run --locked -j 1 -- --demo
```

## Themes

Choose the theme, mode and accent in **Settings → Appearance**. The default theme follows your server's accent colour. Other built-in presets are Weizen, Kornblume, Mohn, Distel, Halm, Nacht and Hafer.

You can write your own theme as a TOML file in `~/.config/lumen/themes`. A theme defines a name and four seeds, and Lumen derives every colour role from them:

```toml
name = "Heide"
mode = "dark"
accent = "#b06ab3"
neutral = { hue = "accent", tint = 0.008 }
depth = 0.150
```

Lumen watches the folder while it runs, so saved changes apply within a second. A `[roles]` table can override individual colours, including `beam-1`, `beam-2` and `beam-3` for the three parts of the mark. Theme errors appear in **Settings → Appearance**.

## Render without a display

Debug builds render to PNG without opening a window:

```sh
cargo build --locked -j 1
VK_DRIVER_FILES="$LAVAPIPE_ICD" target/debug/lumen --snap /tmp/lumen.png
```

[AGENTS.md](AGENTS.md) lists the debug scenes, the checks to run before a change and where Silo documents its playback API.
