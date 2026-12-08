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

Wordmark and lockups follow.

## Colour

| Token | Value | Role |
|-------|-------|------|
| red | `#C8102E` | brand red: app icon tile, coloured mark |
| white | `#FFFFFF` | mark on the red tile |

Red is brand only. It does not appear in the app interface.

## Regenerating

```bash
rsvg-convert -w 1024 -h 1024 logo/shotix-app-icon.svg -o logo/png/shotix-app-icon.png
```

The platform app icons are generated from `logo/png/shotix-app-icon.png`.
