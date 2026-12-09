<p align="center">
  <img src="brand/logo/shotix-banner.svg" alt="Shotix" width="640">
</p>

# Shotix

Shotix takes full-page screenshots of websites at several screen sizes, in
light and dark, in one run. Paste your URLs, pick the sizes and the colour
scheme, and get one image per page, size and theme. Use it as a desktop app or
from the command line.

## Features

- Full-page screenshots, including lazy-loaded images and content that only
  appears on scroll.
- Several viewport sizes per run, such as desktop and phone, with optional
  touch and mobile emulation.
- Light, dark or both colour schemes per page.
- Hide cookie banners and other page elements, and set cookies before the page
  loads.
- Save URL lists as collections and reusable settings as presets, and share
  them as `.shotix.json` files.
- A command line tool with the same engine, for scripts and CI.
- Available in English, German, French and Polish.

## Install

### macOS

```sh
brew install --cask noixdev/tap/shotix
```

Or download the `.dmg` from the
[latest release](https://github.com/NoiXdev/shotix/releases/latest) and drag
Shotix to Applications. The Homebrew cask also puts the `shotix` command on
your `PATH`. Shotix needs macOS 13 (Ventura) or later.

### Windows

Download the installer from the
[latest release](https://github.com/NoiXdev/shotix/releases/latest). The
installer is not code-signed yet, so Windows SmartScreen may warn you: choose
"More info", then "Run anyway".

### Linux

Download the `.deb` (Debian, Ubuntu) or the `.rpm` (Fedora and others) from the
[latest release](https://github.com/NoiXdev/shotix/releases/latest).

## First steps

1. Start Shotix. On the first launch it downloads a browser engine once, about
   130 MB, and shows the progress. The "Take screenshots" button unlocks when it is ready.
   If you would rather use a browser that is already installed, choose "Own
   browser" under Advanced settings.
2. Paste one URL per line, or load a text file with a list.
3. Pick the sizes and the colour scheme.
4. Press "Take screenshots" (Cmd+Enter on macOS, Ctrl+Enter elsewhere). Open the folder when
   it is done.

## Command line

The app includes the `shotix` command. With the Homebrew cask it is on your
`PATH`; otherwise it sits next to the app (on macOS at
`Shotix.app/Contents/MacOS/shotix`). Separate command line archives for Linux
and Windows are attached to each release, which suits CI.

```sh
# One page, two sizes, light and dark
shotix https://example.com --sizes 1520x949,390x774 --theme light,dark --out ./shots

# A list of URLs, one per line, as machine-readable events
shotix urls.txt --json

# Settings from a saved preset file
shotix https://example.com --preset my-preset.shotix.json
```

Run `shotix --help` for every option. Explicit flags override a collection or
preset. The exit code is 0 when every shot succeeded. It is 1 when any shot
failed, the run was cancelled, a runtime error occurred, or no URL was given;
2 for invalid arguments; 130 after a second Ctrl+C; 141 when standard output
was closed early, for example by `| head`.

Environment variables:

- `SHOTIX_CHROME`: path to an installed browser you choose, used instead of
  the downloaded one, like "Own browser" in the app (the `--chrome` flag does
  the same).
- `SHOTIX_HOME`: a folder that replaces the default locations for settings and
  data.

## Documentation

- Docs: <https://docs.noix.dev/shotix/>
- Website: <https://www.noix.dev/en/projects/shotix>

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems as described
in [SECURITY.md](SECURITY.md).

## Licence

[MIT](LICENSE), Copyright (c) 2026 NoiXdev.

Third-party components are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md);
their full licence texts are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
The licence (`LICENSE`, shipped as `LICENSE.txt` in the apps), the notices table and
`THIRD-PARTY-LICENSES.txt` are included in every download.
