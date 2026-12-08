# Shotix brand assets

Shotix is a NoiXdev product. The brand keeps the existing red app icon: a
browser window that drops its page down as an image.

## Mark

A browser window (three dots in the title bar, three lines of text) with a
down arrow below it. Solid shapes on a 1024 grid: 34-unit frame, 25-unit text
lines with round caps. Redrawn from the original icon; the geometry is measured
from it, so the two read as the same logo.

| File | Use |
|------|-----|
| `logo/shotix-mark.svg` | the mark on its own, in brand red (`#C8102E`) |
| `logo/shotix-mark-mono.svg` | single colour, inherits `currentColor` |
| `logo/shotix-app-icon.svg` | 1024 app icon: white mark on a red rounded tile (824 tile, 186 corner radius) |

PNG exports live in `logo/png/`; `shotix-app-icon.png` (1024 px) is the
source for every platform app icon.

## Wordmark and lockups

The wordmark is JetBrains Mono ExtraBold, tracking `-0.045em`, with the final
`x` in red (mirrors the `X` in NoiXdev). Text is outlined to paths, so there is
no font dependency at render time. In the lockups the mark is sized to the
wordmark: its window is slightly taller than the letters, and its arrow drops
below the baseline.

| File | Use |
|------|-----|
| `logo/shotix-wordmark.svg` / `-light.svg` | wordmark only (dark / light backgrounds) |
| `logo/shotix-lockup.svg` / `-light.svg` | mark + wordmark, horizontal (dark / light backgrounds) |
| `logo/shotix-banner.svg` | 1000x320 README / social banner on ink |
| `logo/shotix-avatar.svg` | 1024 square, red mark on ink, for profile avatars |

The dark variants are transparent (foreground `#F2F4F8`); the banner and avatar
carry their own ink background. PNG exports (1200 px wide; banner 1000x320,
avatar 1024 px) live in `logo/png/`.

## Colour

| Token | Value | Role |
|-------|-------|------|
| ink | `#0E1117` | background on dark; wordmark on light |
| text | `#F2F4F8` | wordmark and mark on dark |
| red | `#C8102E` | brand red: final `x` on dark, app icon tile, avatar mark |
| red-deep | `#A30D26` | final `x` on light backgrounds |
| paper | `#F6F4EF` | light background for the light variants (warm off-white) |
| white | `#FFFFFF` | mark on the red tile |

Machine-readable in `tokens.json`.

Contrast (WCAG relative luminance):

| Pair | Ratio | Threshold |
|------|-------|-----------|
| red `#C8102E` on ink `#0E1117` | 3.21:1 | 3:1 large text / graphics: pass |
| red-deep `#A30D26` on white `#FFFFFF` | 7.95:1 | 3:1 large text: pass (also 4.5:1) |
| red-deep `#A30D26` on `#F6F4EF` | 7.23:1 | pass |
| text `#F2F4F8` on ink | 17.16:1 | pass |
| ink on white | 18.90:1 | pass |

Red on ink only clears the 3:1 bar for large text and graphics (the wordmark
`x`, the mark); do not use it for body text on dark.

Red is brand only. It does not appear in the app interface.

## Regenerating

The wordmark, lockups, banner and avatar are generated with opentype.js from
JetBrains Mono ExtraBold (JetBrainsMono-2.304) using the same approach as the
Hortix brand tools; the generator is not kept in this repo. PNGs:

```bash
cd logo
for f in shotix-wordmark shotix-wordmark-light shotix-lockup shotix-lockup-light; do
  rsvg-convert -w 1200 "$f.svg" -o "png/$f.png"
done
rsvg-convert -w 1000 -h 320 shotix-banner.svg -o png/shotix-banner.png
rsvg-convert -w 1024 -h 1024 shotix-avatar.svg -o png/shotix-avatar.png
```

App icon:

```bash
rsvg-convert -w 1024 -h 1024 logo/shotix-app-icon.svg -o logo/png/shotix-app-icon.png
```

The platform app icons are generated from `logo/png/shotix-app-icon.png`.
