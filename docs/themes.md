# Themes

In **Settings → Appearance**, choose a card to apply the theme to both modes. Click a circle to change just its light or dark variant. Hover over a circle to see its name and mode.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/themes-dark.png" />
    <img src="images/themes-light.png" width="840" alt="Lumen Appearance settings showing built-in presets and colour controls." />
  </picture>
</p>

The sun and moon mark your light and dark choices. You can pair variants from different cards, such as Tokyo Night’s **Day** and Catppuccin’s **Mocha**. Picking a variant leaves the mode unchanged. **System** follows the desktop and uses the matching palette. **Light** and **Dark** keep that mode until you switch it.

The first time you change a built-in theme under **Colours**, Lumen makes a copy such as **Copy 1 of Weizen** and selects it. Only the displayed variant changes. Further edits go to the same copy. **Reset** switches back to the original without deleting the copy.

Click **Duplicate theme** on any card to copy all its variants and metadata. Use the pencil on a local card to rename it. Hover over the info icon next to the name for the author, version and description.

**New theme** starts with the current colours and lets you enter your own name and details. **Import** saves a TOML file in your themes folder. To put the selected theme on the clipboard, use **Copy theme TOML** under **Theme files**.

## Built-in themes

The default **Server** theme picks up your Silo server's accent colour and falls back to Weizen when no server accent is set.

| Preset | Mode | Character |
| --- | --- | --- |
| Server | Dark or light | Follows the connected server's accent |
| Weizen | Dark or light | Warm wheat gold |
| Kornblume | Dark or light | Cornflower blue |
| Mohn | Dark or light | Poppy red |
| Distel | Dark or light | Thistle violet |
| Halm | Dark or light | Meadow green |
| Nacht & Hafer | Light or dark | Hafer on warm paper and Nacht on black |
| Catppuccin | Light or dark | Latte, Frappé, Macchiato and Mocha |
| Tokyo Night | Light or dark | Day, Night and Storm |

The Catppuccin and Tokyo Night variants use the original accent and derive Lumen’s neutral colours from the base colour of each palette.

**Settings → Appearance** also has toggles for **Tint detail pages from artwork** (matches the page tint to each title's poster) and **Film grain on backdrops** (adds subtle grain to dark backdrops to reduce gradient banding).

## How seeds work

Lumen derives the interface colours from four values in each variant.

- **Accent.** Primary button fills, active indicators, focus rings, and links.
- **Neutral hue.** The angle the greys lean toward, either following the accent or fixed in degrees (`0` to `360`).
- **Tint.** How much chroma the greys carry (`0` for neutral grey up to `0.03`).
- **Depth.** Background lightness in dark mode (`0` for pure black up to `0.25`). Light mode ignores it.

Lumen saves copies as separate TOML files in the themes folder. The colour controls update files in Lumen's own format. For hand-written files in other formats and symbolic links, Lumen makes a copy first so it won't overwrite your work.

## Write your own theme

Click **Open themes folder** in **Settings → Appearance** and put a `.toml` file there. If the folder has no theme yet, Lumen adds a commented `example.toml` to start from.

| System | Themes folder |
| --- | --- |
| Linux | `~/.config/lumen/themes`, or `$XDG_CONFIG_HOME/lumen/themes` when that is set |
| macOS | `~/Library/Application Support/dev.zekurio.Lumen/themes` |
| Windows | `%APPDATA%\lumen\themes` |

Keep as many themes as you like in this folder, one per `.toml` file. For example, `heide.toml` and `matugen.toml` appear as separate cards in **Settings → Appearance**. Lumen skips files whose names start with a dot.

The required `name` identifies the theme. Choose a name distinct from your other themes and the built-in presets. Lumen reserves `My theme` for older settings. Renaming a theme in Settings changes only `name`, not the file name. You can rename the file without changing your selection.

The optional `author`, `version` and `description` appear in the card's info tooltip and in the TV theme picker. Write each as a non-empty quoted string, including the version. Put them above the first `[[variants]]` so they apply to the whole theme.

```toml
name = "Heide"
author = "Mira"
version = "1.0.0"
description = "Heather purple on warm greys."

[[variants]]
name = "Morning"
mode = "light"
accent = "#824299"

[[variants]]
name = "Evening"
mode = "dark"
accent = "#cf88d3"
neutral = { hue = 300, tint = 0.012 }
depth = 0.15

[variants.roles]
danger = "#ff8a70"
```

Give each variant a unique name and a mode. You can include several variants for the same mode. Lumen chooses the first matching variant until you pick another. Put role overrides directly after the variant they belong to. In this example, only Evening changes the danger colour.

Older files with the colours directly under the theme name accept the same optional metadata. If the file omits `mode`, Lumen creates separate light and dark variants from the same colours. The following keys describe the original single-palette format.

| Key | Allowed values | Default |
| --- | --- | --- |
| `name` | Non-empty string (cannot be `"My theme"`) | Required |
| `mode` | `"dark"` or `"light"` (omit to support both) | Both |
| `accent` | `"server"` or a colour | `"server"` |
| `neutral.hue` | `"accent"` or degrees from `0` to `360` | `"accent"` |
| `neutral.tint` | Number from `0` to `0.03` | `0.008` |
| `depth` | Number from `0` to `0.25` | `0.15` |
| `[roles]` | Map of role name to colour | Derived |

Colours accept `#rgb`, `#rrggbb`, `#rrggbbaa`, or `oklch(L C H)` with optional `/ alpha` (`L` can be a fraction like `0.70` or a percentage like `70%`, and `H` may include `deg`).

## Override individual roles

Use `[variants.roles]` for a named variant. In an older single-palette file, use `[roles]` as shown below.

```toml
name = "Heide"
mode = "dark"
accent = "#b06ab3"

[roles]
danger = "#ff8a70"
beam-1 = "#fff0b0"
beam-2 = "#ffb84f"
beam-3 = "#fc6840"
```

Lumen supports the following role names.

- **Surfaces:** `sunken`, `bg`, `surface-1`, `surface-2`, `surface-3`
- **Text:** `fg`, `fg-2`, `fg-3`, `fg-4`
- **Borders:** `line`, `line-2`
- **Accent:** `accent`, `accent-hi`, `accent-lo`, `on-accent`, `accent-text`, `accent-tint`, `accent-line`
- **Lumen mark:** `beam-1`, `beam-2`, `beam-3` (light to dark)
- **Status:** `danger`, `warn`, `ok`, `info`
- **Over artwork:** `ink`, `on-ink`, `on-ink-2`, `scrim`
- **Shadows:** `shadow-far`, `shadow-near`

## Live reload

Lumen checks the themes folder twice a second while it runs. When a file changes, it waits until the file has stayed the same for 0.1 seconds, then reads the folder again. If the theme in use changed, the window takes the new colours. You do not need to restart Lumen or send it a signal.

- A theme that changed while Lumen was closed has its new colours at the next start.
- Links work, including links into the Nix store. Lumen reloads when a link points to another file.
- If you break the theme in use, or delete its file, the window keeps the last colours that worked.
- If you change `name` in a text editor, Lumen treats it as a new theme. Use the pencil in Settings to keep your selection.
- A copy no longer follows changes to its source. Select the original card to follow its file again.

## Colours from your wallpaper with matugen

[matugen](https://github.com/InioX/matugen) picks a palette from your wallpaper and fills in templates with it. Lumen has a template with a light and a dark variant, [assets/themes/matugen.toml](../assets/themes/matugen.toml).

1. Save the template as `~/.config/matugen/templates/lumen.toml`.

   ```sh
   curl --create-dirs -o ~/.config/matugen/templates/lumen.toml \
     https://raw.githubusercontent.com/zekurio/lumen/main/assets/themes/matugen.toml
   ```

2. Add it to `~/.config/matugen/config.toml`. On macOS and Windows, change `output_path` to the themes folder from the table above.

   ```toml
   [templates.lumen]
   input_path = "~/.config/matugen/templates/lumen.toml"
   output_path = "~/.config/lumen/themes/matugen.toml"
   ```

3. Run matugen with your wallpaper.

   ```sh
   matugen image ~/Pictures/wallpaper.jpg
   ```

4. Choose **Matugen** in **Settings → Appearance**. You only do this once.

From then on, Lumen changes colour each time matugen runs. It needs no `post_hook`. Both variants are in the file, so the light and dark switch in Lumen keeps working whichever mode matugen ran in.

The template takes the surfaces, text and danger colour from matugen as well as the accent. To take only the accent and let Lumen derive the rest, delete both `[variants.roles]` tables from your copy.

Other generators work the same way. Have them write a theme file with a fixed `name` into the themes folder.

## Troubleshooting

If Lumen cannot use a theme file, **Settings → Appearance** lists the file name and the reason. The other files still load. If two files use the same theme name, Lumen keeps the first in file name order. Change the `name` in the other file to give it its own card. The list updates when you save the file.
