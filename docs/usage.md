# Using Lumen

[Install](../README.md#install) · [Sign in](#sign-in) · [Browse](#browse-your-library) · [Request](#request-films-and-series) · [TV mode](#tv-mode) · [Watch](#watch) · [Shortcuts](#keyboard-shortcuts) · [Updates](#updates) · [Local files](#local-files)

## Sign in

Enter your Silo server address on the start screen and press **Connect** or **Enter**. You can also hand Lumen the address on the command line:

```sh
lumen --server https://media.example.org
```

Lumen uses whichever sign-in method your server offers.

- **Browser sign-in.** Compare the eight digits shown in Lumen with the code on the approval page, or type the code on another signed-in device. In TV mode, scan the QR code with your phone instead.
- **Password sign-in.** Enter your username and password directly when the server enables password login.

After sign-in, pick a profile and enter its PIN if it is locked. You can switch profiles later from **Avatar → Switch profile** or **Settings → Profiles**. Switching from the avatar reloads the household list, including any profiles added since sign-in.

Lumen stores its refresh token in Windows Credential Manager, macOS Keychain or Linux Secret Service. If the credential store is unavailable, you can still watch normally and sign in again on the next launch. **Sign out** in **Settings → Server** (or the avatar menu) clears the saved login.

If Lumen can’t read a saved login, reopen Lumen to retry before signing in manually. A manual sign-in after that warning lasts for the current run. Lumen leaves the unreadable entry alone and skips it on the next launch.

On macOS, Keychain may ask for access again after you update an ad-hoc signed preview. If the prompt keeps returning, please [report it](https://github.com/zekurio/lumen/issues/2) with the macOS and Lumen versions and whether it happens on the same build or only after updates. Leave out passwords, server addresses and sign-in codes.

## Browse your library

Home follows the section order configured for your profile. Scroll vertically anywhere on the page, even with the pointer over a horizontal row. To move sideways along a row, use a horizontal touchpad gesture, hold **Shift** while scrolling, or click the row arrows.

<p align="center">
  <img src="images/home.png" width="840" alt="Lumen Home screen showing Tidewater in the hero banner and Continue Watching cards below." />
</p>

- **Search.** Press **Ctrl+K** (**⌘K** on macOS) (or click the search field in the header) to search across all libraries.
- **Movies and Shows.** Each lists everything your server has, whichever library it is in. **Filter** narrows them by genre, year, rating, age rating, language or library. What you set shows next to the title, and a click takes it off again. You can also change the sort order, or switch between grid and list.
- **Cards.** Click a poster or Continue Watching card to open details, or click the round play button over the artwork to start immediately. With a card focused, **Enter** opens details, **P** starts playback, and **Shift+F10** (**Control+Return** on macOS) opens the same menu as a right-click.
- **Details.** Add or remove from your watchlist, toggle favourite or watched state, switch files with **Change version**, and browse seasons and episodes horizontally. The episode row opens near your current episode. Select a cast or crew portrait to see that person’s biography and titles in your library when Silo supplies a person ID.
- **Notifications.** The bell opens your profile’s inbox. The check marks one notification as read. **Mark all read** applies to the inbox snapshot you opened. The × marks an unread entry as read and hides it on this device. Once the inbox is read, **Dismiss read** hides all displayed entries on this device. Other devices keep the entries.
- **Pinned title bar.** As you scroll down a detail page, the title and **Play** or **Resume** button stay pinned under the header. Click the title to jump back to the top, or use the back arrow, **Alt+Left**, or **Escape** to return to the previous page.

## Request films and series

When your server takes media requests and your profile may make them, **Requests** appears in the header. It starts with what you asked for, followed by the server’s rows of films, series, studios, networks and genres.

- **Find a title.** Search as usual. Titles your library doesn’t have are listed under **Not in your library**. **See all** opens everything that was found.
- **Request.** Open a title and press **Request**. For a series, Lumen selects the seasons that have aired. Change the selection or press a season’s poster to ask for just that one. For a series in your library, **More → Request more seasons** leads there.
- **Follow along.** The title’s page shows how far your request is: requested, approved, downloading, in the library. **My requests** lists everything your account asked for, with what didn’t work out first.
- **Take it back.** **Cancel request** withdraws a request while nothing has been downloaded. **Remove request** clears one that failed.
- **Notify me** appears on titles someone else already asked for. Silo then tells you when they arrive.

A sign on a poster shows the state of a request: a clock while it waits for approval, an arrow while it downloads, a check once it is in the library, and an exclamation mark when it was declined or failed. Whether a request needs approval, and how many you can make, is up to the server.

## TV mode

Turn on **Settings → Appearance → TV mode** or press **F9**. Lumen remembers the choice on this device. Launch with `lumen --tv` to use TV mode for one session. Full screen is a separate control.

| Action | Keyboard | Controller (Xbox layout) |
| --- | --- | --- |
| Move focus | Arrow keys | D-pad or left stick |
| Select | Enter | A |
| Close or go back | Esc | B |
| Jump between the sidebar and the page | F2 | Start |
| Search | Ctrl+K or ⌘K | Y |
| Open a title’s actions | Menu or Shift+F10 | X |
| Move between groups | Shift+Tab or Tab | Left or right bumper |
| Open the on-screen keyboard in a field | Enter or F8 | A |
| Delete a character | Backspace | X |
| Toggle full screen | F11 | Select / View |

Move left from the first card in a row to reach the sidebar, which opens over the page. Press right to return to the same card. From top to bottom it has your profile, Search, Movies, Shows, Favourites and Requests, with Settings at the bottom. Your profile leads to notifications, your watchlist, Watch Party, switching profiles and signing out.

Press **Esc** or **B** to get from any of these pages back to Home. Settings return to the page you came from. If the server has more libraries than the sidebar shows, open **Libraries** at the top of a library to choose another one.

In a library, move up from the first row to reach **Sort and filter**. Sorted by title, a long library has its letters along the right edge. Move right from the last column and up or down to jump. On a title’s page, **Details** opens the full synopsis, the credits and the media information. A title you can request has it too, with the synopsis.

Menus open as a list along the right edge. Press left or **B** to close one.

**Settings** lists its pages on the left and shows each one as you pass it. Press right or **A** to go into a page, and left or **B** to come back. A setting with several choices opens them in a sheet. **Settings → Controls** shows what each button does. Making themes and adding theme files need the desktop layout.

To type with a remote or a controller, open the keyboard in a field, move to a character and press **A**. Select **Shift** once for one capital and twice to keep them on. **&?!** shows the other characters. **X** deletes, **B** closes the keyboard, and **Start** submits the text. The keyboard has umlauts when Lumen is in German. A real keyboard types into the same field and closes it.

**Search** has its own keyboard and shows titles as you type. Move right from its last column to reach them, and left to come back. **Notifications** are in the profile menu. **Enter** opens a title and marks the notification as read, and **X** offers to mark or dismiss it.

### During playback

The picture is alone until you press something. **A** or **Enter** pauses and brings up the controls, up or down brings them up without pausing, and left and right skip by the intervals in **Settings → Playback**. The controls go away again a few seconds after the last press while the video plays.

On the seek bar, left and right move the marker and show where it is. Hold the arrow to move faster. **A** or **Enter** plays from there, and **B** or **Esc** puts the marker back. **More** holds the episodes, speed, chapters, subtitle search, watch party and playback info.

**B** or **Esc** closes what is on top, a list first and then the controls, and leaves the player when nothing is left. When **Skip intro** or the next episode is offered, it is ready to press. **Stay here** keeps you on this episode.

**X** or **Start** toggles playback, **Y** opens subtitles, and the bumpers skip back or forward. Controller input is active only while the TV window has focus.

## Settings

- **Appearance** applies changes immediately. Click a card to set both palettes or a circle to change only its light or dark palette. Neither changes the mode. **System** follows your desktop using the selected light and dark variants. Editing a preset creates a numbered copy and changes only the current variant. Use the duplicate button to copy any card and the pencil to rename a local theme. **New theme** lets you enter your own details. **Import** adds a TOML file. **Language** switches between English and German, or follows your desktop with **System**.
- **Playback** lets you set the default resolution and bitrate tier, or leave quality on Auto. Silo chooses the stream for each title. The skip buttons and skip shortcuts share the same intervals. Set each direction independently from 5 to 60 seconds.
- **Server** shows film, series, file and storage totals, a 24-hour breakdown of playback methods, and up to five playing or paused titles with the total session count. Silo controls which sections the primary profile can see. They refresh every 30 seconds while the pane is open.
- **About & updates** shows the Lumen version, platform, player engine and connected server. **Copy info** copies the local version, platform and player details without the server address or profile name.

## Updates

Open **Settings → About & updates** on desktop or TV. The installer selects the initial channel. **Stable** follows published releases. **Nightly** follows daily builds when there are changes on `main`. Switching checks the selected channel immediately. If it offers an older version, Lumen waits for you to confirm the downgrade.

On Stable, **Try release candidates** appears when a newer candidate is available. You’ll get fixes for that version and its final release, then return to Stable. Installing a candidate directly has the same effect. Turn the option off to leave testing early.

Packaged builds check GitHub shortly after launch and every six hours. **Check for updates** runs a check now. The Windows per-user installer, a writable Lumen AppImage and a writable standalone macOS app support automatic downloads. Lumen verifies the signed release information and the download before offering **Restart and install**. It won’t restart during playback. Turn off **Download updates automatically** to choose when to download.

For Nix, distribution packages, tarballs and read-only installs, **View release** opens the downloads. Update with your usual installation method. Choosing a channel in Lumen doesn’t change your package manager’s configuration. Local Cargo builds don’t check for updates.

## Watch

Silo chooses between direct play, remuxing, and transcoding based on what your device reports. Open **Video quality** in the lower player bar to see the active route and pick another quality. On a narrow window, open **More controls** to reach it.

<p align="center">
  <img src="images/watch.png" width="840" alt="Lumen video player showing chapter segments on the seek bar, playback time, end time, quality badges, and track controls." />
</p>

- **Seek previews.** Hover over the seek bar to see thumbnails when Silo has generated trickplay previews for that version.
- **Audio and subtitles.** Press **A** to switch audio tracks and **C** to switch subtitles.
- **Subtitle search.** When your server has a subtitle provider configured, open **Subtitles → Search for subtitles** and enter a language code such as `en`, `de`, or `pt-BR`. **Save & use** stores the track on Silo for that version and activates it right away.
- **Playback preferences.** Open **Settings** to pick default audio and subtitle languages, audio output device, subtitle text size (75% to 200%), automatic intro skipping, and automatic next-episode playback.

Lumen sends playback progress and the final stop position back to Silo. If a stream drops, it reconnects, and if libmpv fails to decode a route, Lumen asks Silo for a fallback route.

On Linux and macOS, video plays in up to 4K, decoded and drawn on the GPU. On Linux, HDR10, HLG and Dolby Vision show in HDR on an HDR display when your Wayland compositor supports it. Other displays get a tone-mapped picture, and so does every display on macOS for now. Dolby Vision plays from its HDR10 or HLG base picture. Profile 5 has none and needs an FFmpeg with the `libplacebo` filter, which the macOS app includes. Without the filter, Lumen asks Silo for another route.

On Windows, and without a suitable GPU driver, video is SDR at up to 1920×1080. Higher-resolution sources scale down.

## Watch parties

When your Silo server supports Watch Together, open **Watch Party** using the people icon next to the bell. Paste a room code or an invite link from the same server and choose **Join**. To invite others, choose **Host a party** or **Create a vote room**, then copy the room code or invite link.

In [TV mode](#tv-mode), open **Watch Party** from the profile menu. The room code is shown large enough to read out, and **Join with a code** takes one from someone else.

Close the panel to browse while staying in the room. Open a movie or series and choose **More → Watch Party**. For a specific episode, use the people icon on its thumbnail.

- In a host-led room, choose a title and wait for guests to mark themselves ready. **Play for everyone** starts the selection. If Silo offers a shared resume point, you can start there instead.
- In a voting room, anyone can suggest a title or vote. The host presses **Play** beside the chosen suggestion.
- In the player, open **Watch Party** to see who is connected. The host can allow guests to pause and resume, or to seek as well. Volume, audio, subtitles and quality stay local. Silo controls episode changes and keeps playback at normal speed.
- **Back** leaves the player and keeps you in the room. **Join playback** catches up with the group. Guests can **Leave party**. The host can **Stop for everyone** to return to the lobby or **End party for everyone** to close the room.

## Keyboard shortcuts

In **Settings → Shortcuts**, select a key and press the new one, with modifiers if you like. If another action has it, the two swap. **Backspace** removes the key, **Esc** cancels and **Restore defaults** brings all of them back. `Esc`, `Enter`, `Space`, `Tab`, the arrows and the digits are fixed, and so are the system's own shortcuts. The table shows the defaults.

| Action | Shortcut |
| --- | --- |
| Search | `Ctrl+K` (macOS `⌘K`) |
| Go back | `Alt+Left` (macOS also accepts `⌘[` and `⌘←`) |
| Open focused item | `Enter` |
| Play focused library title | `P` |
| Card context menu | `Shift+F10` or the Menu key (macOS also accepts `Control+Return`) |
| Play or pause | `Space` / `K` |
| Skip back or forward (10 seconds by default) | `Left` / `Right` or `J` / `L` |
| Volume up or down | `Up` / `Down` |
| Mute | `M` |
| Full screen | `F` on all platforms, `F11` or `Alt+Enter` on Windows and Linux, `⌃⌘F` on macOS |
| Audio tracks | `A` |
| Subtitles | `C` |
| Skip intro or credits | `S` |
| TV mode | `F9` |
| Sidebar in TV mode | `F2` |
| On-screen keyboard in TV mode | `F8` |
| Previous or next episode | `Shift+P` / `Shift+N` |
| Playback speed | `<` / `>` |
| Jump to 0% through 90% | `0` to `9` |
| Close menu, exit full screen, or go back | `Esc` |

## Local files

Lumen keeps its settings and themes in one folder.

| System | Folder |
| --- | --- |
| Linux | `~/.config/lumen`, or `$XDG_CONFIG_HOME/lumen` when that is set |
| macOS | `~/Library/Application Support/dev.zekurio.Lumen` |
| Windows | `%APPDATA%\lumen`, or `%USERPROFILE%\AppData\Roaming\lumen` when `APPDATA` is missing |

| Path | Contents |
| --- | --- |
| `connection.toml` | Server type, server address, stable device ID, sign-out flag, playback preferences, shortcut bindings, language, and locally dismissed notification IDs per server and profile. |
| `appearance.toml` | Selected theme, preferred light and dark variants, colour mode and any adjustments made in **Settings → Appearance**. |
| `updates.toml` | Update channel, candidate target, download preference and last verified versions. |
| `themes/*.toml` | Your own themes. Lumen reloads them while it runs. See [Themes](themes.md). |

Passwords, profile PINs, and refresh tokens are never written to these files. Refresh tokens live in your desktop keyring under `dev.zekurio.Lumen.silo`, scoped to the exact server URL.

The artwork cache holds up to 512 MiB of posters and backdrops in the system's cache folder. You can delete it at any time. Lumen never writes presigned or token-bearing URLs to disk.

| System | Artwork cache |
| --- | --- |
| Linux | `~/.cache/lumen/artwork` |
| macOS | `~/Library/Caches/dev.zekurio.Lumen/artwork` |
| Windows | `%LOCALAPPDATA%\lumen\cache\artwork`, or under `%USERPROFILE%\AppData\Local` when `LOCALAPPDATA` is missing |

On Linux and macOS, `XDG_CACHE_HOME` moves the cache to `$XDG_CACHE_HOME/lumen/artwork`. Verified update downloads live in `updates/` beside `artwork/`.

On macOS, the first start copies settings and themes from `~/.config/lumen` if the Application Support folder does not exist yet. For this folder, macOS ignores `XDG_CONFIG_HOME`, because an app opened from the Dock would not see it.
