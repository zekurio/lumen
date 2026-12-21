# Themes

In **Settings → Appearance**, choose a card to apply the theme to both modes. Click a circle to change just its light or dark variant. Hover over a circle to see its name and mode.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/themes-dark.png" />
    <img src="images/themes-light.png" width="840" alt="Lumen Appearance settings showing built-in presets and colour controls." />
  </picture>
</p>

The sun and moon mark your light and dark choices. You can pair variants from different cards, such as Tokyo Night’s **Day** and Catppuccin’s **Mocha**. Picking a variant leaves the mode unchanged. **System** follows the desktop and uses the matching palette. **Light** and **Dark** keep that mode until you switch it.

The sliders edit only the variant shown under **Your colours**. **Reset** restores the displayed theme. **Create theme** saves a named copy of all variants in that theme. **Add theme** imports a TOML file into your themes folder. The copy button on any card puts that theme’s TOML on the clipboard without switching themes.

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

**Settings → Appearance** also has toggles for **Tint pages with their artwork** (detail pages borrow a colour from the poster) and **Film grain on backdrops** (subtle noise over dark scrims to hide gradient banding).

## How seeds work

Lumen derives the interface colours from four values in each variant.

- **Accent.** Primary button fills, active indicators, focus rings, and links.
- **Neutral hue.** The angle the greys lean toward, either following the accent or fixed in degrees (`0` to `360`).
- **Tint.** How much chroma the greys carry (`0` for neutral grey up to `0.03`).
- **Depth.** Background lightness in dark mode (`0` for pure black up to `0.25`). Light mode ignores it.

Adjusting any slider in Settings saves your customisation as `"My theme"` in `appearance.toml` so it survives restarts.

## Write your own theme

Open the themes folder from **Settings → Appearance** and drop a `.toml` file there. It lives inside the [configuration folder](usage.md#local-files), normally `%APPDATA%\lumen\themes` on Windows, `~/Library/Application Support/dev.zekurio.Lumen/themes` on macOS or `~/.config/lumen/themes` on Linux. Lumen watches the directory while running and reloads changes within a second. Hidden files are ignored.

```toml
name = "Heide"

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

Older files with the colours directly under the theme name still work. If the file omits `mode`, Lumen creates separate light and dark variants from the same colours. The following keys describe the original single-palette format.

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

## Troubleshooting

Lumen reports unknown keys. If a theme file fails to parse or contains an out-of-range value, Lumen lists the filename and the exact reason in **Settings → Appearance** so you can fix it without restarting.
