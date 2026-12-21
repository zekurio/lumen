# Themes

Choose a preset, switch between **System**, **Dark**, and **Light**, or tune the palette live in **Settings → Appearance**.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/themes-dark.png" />
    <img src="images/themes-light.png" width="840" alt="Lumen Appearance settings showing built-in presets, accent and neutral sliders, and the live preview." />
  </picture>
</p>

## Built-in presets

The default **Server** theme picks up your Silo server's accent colour and falls back to Weizen when no server accent is set.

| Preset | Mode | Character |
| --- | --- | --- |
| Server | Dark or light | Follows the connected server's accent |
| Weizen | Dark or light | Warm wheat gold |
| Kornblume | Dark or light | Cornflower blue |
| Mohn | Dark or light | Poppy red |
| Distel | Dark or light | Thistle violet |
| Halm | Dark or light | Meadow green |
| Nacht | Dark | Pure neutral black |
| Hafer | Light | Warm oat paper |

**Settings → Appearance** also has toggles for **Tint pages with their artwork** (detail pages borrow a colour from the poster) and **Film grain on backdrops** (subtle noise over dark scrims to hide gradient banding).

## How seeds work

Every Lumen theme starts from four OKLCH values and derives the rest of the interface from them:

- **Accent.** Primary button fills, active indicators, focus rings, and links.
- **Neutral hue.** The angle the greys lean toward, either following the accent or fixed in degrees (`0` to `360`).
- **Tint.** How much chroma the greys carry (`0` for neutral grey up to `0.03`).
- **Depth.** Background lightness in dark mode (`0` for pure black up to `0.25`). Light mode ignores it.

Adjusting any slider in Settings saves your customisation as `"My theme"` in `appearance.toml` so it survives restarts.

## Write your own theme

Open the themes folder from **Settings → Appearance** and drop a `.toml` file there. It lives inside the [configuration folder](usage.md#local-files), normally `%APPDATA%\lumen\themes` on Windows, `~/Library/Application Support/dev.zekurio.Lumen/themes` on macOS or `~/.config/lumen/themes` on Linux. Lumen watches the directory while running and reloads changes within a second. Hidden files are ignored.

```toml
name = "Heide"
mode = "dark"
accent = "#b06ab3"
neutral = { hue = "accent", tint = 0.008 }
depth = 0.150
```

Only `name` is required. Any omitted key falls back to the **Server** preset defaults.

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

Add a `[roles]` table to pin any colour by hand instead of taking the derived value:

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

Supported role names:

- **Surfaces:** `sunken`, `bg`, `surface-1`, `surface-2`, `surface-3`
- **Text:** `fg`, `fg-2`, `fg-3`, `fg-4`
- **Borders:** `line`, `line-2`
- **Accent:** `accent`, `accent-hi`, `accent-lo`, `on-accent`, `accent-text`, `accent-tint`, `accent-line`
- **Lumen mark:** `beam-1`, `beam-2`, `beam-3` (light to dark)
- **Status:** `danger`, `warn`, `ok`, `info`
- **Over artwork:** `ink`, `on-ink`, `on-ink-2`, `scrim`
- **Shadows:** `shadow-far`, `shadow-near`

## Troubleshooting

Unknown keys are rejected rather than silently ignored. If a theme file fails to parse or contains an out-of-range value, Lumen lists the filename and the exact reason in **Settings → Appearance** so you can fix it without restarting.
