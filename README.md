# Korn

A desktop client for the [Silo](https://siloserver.org) media server. Browse your films and series, pick up an episode from Continue Watching, or search across libraries with **Ctrl+K**. [Rune](https://github.com/anomalyco/rune) draws the interface and libmpv plays the video.

## Run it

You need x86_64 Linux with Nix flakes enabled and a Silo server that supports the native v2 API and playback protocol v3.

```sh
nix run .
```

Choose **Connect to a server** and enter the address you use in your browser. You can also give Korn the address at launch.

```sh
nix run . -- --server https://media.example.org
```

Use the sign-in method your server offers. For browser sign-in, compare the eight digits shown in Korn with the ones on the approval page. You can also enter the code on another signed-in device. After approval, choose your profile and enter its PIN if prompted.

Korn stores a refresh token in the desktop keyring through Secret Service. If the keyring is unavailable, you can still watch and sign in again next time. **Sign out** removes the saved login. The server address, a device ID, sign-out state and playback preferences live in `$XDG_CONFIG_HOME/korn/connection.toml` (normally `~/.config/korn/connection.toml`). Passwords, PINs and tokens stay out of that file.

## Watching

Home, libraries, search, artwork, episodes, favourites, the watchlist and notifications come from the selected profile. Choose a file version in a title's details or let Silo pick one. Silo decides between direct play, remuxing and transcoding. The badge in the player shows the chosen route and opens the available quality options.

Use **Space** to pause, **Left/Right** to jump ten seconds, **A** to choose audio, **C** for subtitles and **F** for full screen. **Escape** closes the open menu, leaves full screen or returns to the previous page. Settings lists the other shortcuts and lets you choose language preferences, audio output, subtitle size, intro skipping and automatic next-episode playback.

Hover over the seek bar to see a thumbnail when Silo has generated previews for this version. If your server has a subtitle provider, open **Subtitles → Search for subtitles** and enter a language code such as `en`, `de` or `pt-BR`. **Save & use** stores the track on Silo for this version and selects it for your session.

Korn reports progress and the final position to Silo. It can reconnect after a stream interruption and ask the server for another route if a decoder fails. The current software renderer presents SDR video at up to 1920×1080. Higher-resolution sources can be decoded and scaled down. HDR and Dolby Vision output are not supported yet.

## Development

Enter the shell and use Cargo.

```sh
nix develop
cargo run --locked -j 1
```

If you use direnv, put `use flake .` in `.envrc` and run `direnv allow`.

To explore the interface offline, choose **Look around with sample data** on the start screen or use the demo flag. The demo uses a sample catalogue and simulated playback.

```sh
cargo run --locked -j 1 -- --demo
```

## Themes

Settings, Appearance picks a theme, a mode and an accent. The default theme follows the server's accent colour. The others are named after what grows in a field: Weizen, Kornblume, Mohn, Distel, Halm, Nacht and Hafer.

You can write your own as a TOML file in `~/.config/korn/themes`. A theme is a name and four seeds, and korn derives every colour from them.

```toml
name = "Heide"
mode = "dark"
accent = "#b06ab3"
neutral = { hue = "accent", tint = 0.008 }
depth = 0.150
```

Korn reads the folder while it runs, so a saved change shows within a second. A `[roles]` table pins single colours by hand, and Settings, Appearance lists a file korn could not read with the reason.

## Render without a display

Debug builds render to PNG without opening a window.

```sh
cargo build --locked -j 1
VK_DRIVER_FILES="$LAVAPIPE_ICD" target/debug/korn --snap /tmp/korn.png
```

[AGENTS.md](AGENTS.md) lists the scenes, the checks to run before a change and where Silo documents its playback API.
