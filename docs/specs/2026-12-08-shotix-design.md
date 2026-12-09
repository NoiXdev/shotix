# Shotix — design

Status: for approval · 2026-12-08

## Intent

The agency's internal screenshot tool (`~/_dev/screenshot-app`: Node + Playwright,
a German-only Chromium `--app` window, a shell-script `.app` launcher with
hard-coded paths) becomes **Shotix**, a public NoiX product. It takes full-page
screenshots of websites at several viewport sizes, light and dark, and gets
details right that generic tools miss: lazy images, scroll reveals, cookie
banners, endless sliders, sticky headers in their top state.

It is for two audiences at once:

- **Developers**, who want a command line they can script (`shotix …`).
- **Everyone else** (design, marketing, project managers), who double-click an
  app and never see a terminal.

Why: today the tool only runs on the machine it was built on, only for one customer's
sites, only in German. As a NoiX product it becomes installable by anyone
(signed and notarised on macOS, plus Windows and Linux), maintained in the open
and documented like the other NoiX products.

## Goals

1. **Capture parity** with the current tool. Every technique in `shoot.mjs`
   carries over (see *Capture engine*), and the files are named the same way:
   `<host>_<path-slug>_<width>_<theme>.png`, with `home` as the home-page slug.
2. **One engine, two front ends**: a desktop app (GUI) and a CLI, both running
   the same Rust capture core.
3. **GUI in German, English, Polish and French**. The language follows the
   system on first start and can be switched in the window.
4. **Collections and presets** (see *Collections and presets*), shared between
   GUI and CLI through one JSON format.
5. **Update check** against GitHub Releases. It notifies only and never
   installs.
6. **Release pipeline on the shared NoiX workflow**
   (`NoiXdev/github-workflows` → `create_tauri_changelog_version_release.yaml`):
   signed and notarised universal macOS DMG, Windows installer (unsigned, like
   nfc-keyboard-emulator), Linux bundle, changelog, release notes and the
   Discord announcement.
7. **Complete repository hygiene**: MIT licence, issue and PR templates,
   SECURITY, CONTRIBUTING, CHANGELOG, third-party notices, a licence-compliance
   gate, Dependabot, and conventional commits enforced in CI.
8. **Complete tests** (see *Testing*).
9. **User documentation** in `noix-docs` and a **project page** on `noix.dev`
   (DE + EN).

## Non-goals

- No auto-installing updater (no Tauri updater plugin, no update server).
- No cloud, no accounts, no telemetry. The app only talks to the sites being
  captured, to GitHub for the update check, and once to Google's Chrome for
  Testing download host to fetch the browser.
- No visual diffing, scheduling, PDF export or login flows (basic auth,
  forms). These are possible later and not part of this work.
- No Mac App Store build (sandboxing would block the browser download).
- Windows code signing stays out of scope until there is a certificate. The
  README carries a SmartScreen note.

## Anti-goals (failure even if it "works")

- Screenshots that are worse than today's for the CMS-based sites it is used on today: missing
  lazy images, reveal blocks still hidden, banners visible, sliders jumped.
- An app that needs Node, Rust or any developer tooling installed to run.
- Customer-specific behaviour hard-wired into a public product.
- Public texts (README, website, docs) that name the tech stack (Tauri, Rust,
  Chromium/CDP, Vue …). Technical docs (CONTRIBUTING, specs, plans) may.

## Constraints

- **Repository**: new local folder `~/_dev/shotix`, later
  `github.com/NoiXdev/shotix`. Everything is prepared **locally only**: no
  GitHub repository is created, nothing is pushed, nothing is committed until
  the user asks. `~/_dev/screenshot-app` stays untouched as the reference
  implementation. Its `settings.json` contains a customer URL and another
  user's path, and nothing from it is carried over.
- **Identity**: product `Shotix`, bundle id `dev.noix.shotix` (as Radarix),
  CLI binary `shotix`, Homebrew cask `shotix` in `NoiXdev/homebrew-tap`.
- **Language rules**: code, comments, commits and technical docs in English.
  UI strings come from i18n.
- **Commits**: conventional commits with a `Co-Authored-By: Claude …` footer,
  made only on explicit request.
- **Logo**: the existing motif in `screenshot-app/icon.icns` (browser window
  with a down arrow on a red tile) is the Shotix mark.

## Approaches considered

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | Tauri app, capture engine rewritten in Rust over the Chrome DevTools Protocol; browser downloaded on first run | Fits the shared Tauri release workflow 1:1 and gives a small app (~10 MB) with one engine for GUI and CLI. Costs a rewrite of the orchestration half of `shoot.mjs`; the in-page scripts carry over almost verbatim. |
| B | Tauri app + the existing Node/Playwright code bundled as a sidecar | Keeps `shoot.mjs`, but Playwright packages badly as a single binary (~90 MB per platform) and needs a custom universal macOS build and signing script. Fragile. |
| C | Electron + electron-builder | Keeps the Node code, but there is no shared NoiX workflow for it, the app is 150 MB+ and still downloads Playwright's Chromium. |

The user picked **A**.

## Architecture

```
shotix/
├─ crates/
│  ├─ shotix-core/     capture engine, settings/collection model, browser
│  │                   provisioning, update check (no Tauri, no CLI deps)
│  └─ shotix-cli/      `shotix` binary (clap) on top of shotix-core
├─ src-tauri/          desktop app: window, commands, events → shotix-core
├─ src/                GUI: Vue 3 + @noix-dev/brix-vue (theme `noix`), vue-i18n
├─ brand/              mark, wordmark, lockup, app icon (SVG + PNG)
└─ docs/specs, docs/plans
```

One Cargo workspace. The release workflow gets `rust_workspace`,
`cargo_lock` and `extra_crates` set accordingly, so all crates carry the
release version.

**CLI distribution (my call)**: `shotix-cli` is bundled into the app as a
Tauri sidecar (`externalBin`), so one signed artifact carries both. The
Homebrew cask exposes it with a `binary` stanza (`brew install --cask shotix`
gives the app and the `shotix` command). On Windows and Linux it sits next to
the app executable, and the docs show how to put it on `PATH`. The CLI is also
attached to each release as a standalone archive for **Linux x64 and Windows
x64** (CI use), built by an extra job in Shotix's own `release.yml` after the
shared workflow. *(My call.)* On macOS the CLI comes only through the signed
app and the cask, so no separate notarisation path is needed. The app's own
executable is named `shotix-app` (Tauri `mainBinaryName`), so it cannot clash
with the `shotix` CLI on case-insensitive file systems or in `/usr/bin`.
Linux ships the shared workflow's defaults (.deb, .rpm, AppImage); the CLI
inside an AppImage is not reachable, so there the standalone archive is the
way to get it.
Whether the sidecar goes through the shared workflow's `macos_build_script`
hook or through Tauri's `beforeBuildCommand` is the builder's call. A change to
the shared workflow is allowed if it is backwards compatible and stays local
for now.

### Capture engine (shotix-core)

- **Browser**: Chrome for Testing **chrome-headless-shell**, at a version
  pinned per Shotix release. On first use it is downloaded into the shared
  app-data directory (`<data_dir>/dev.noix.shotix/browser/<version>/`), so GUI
  and CLI use the same copy. Download progress is reported as events; the GUI
  shows the "Setting up the browser" box from the mockup. `SHOTIX_CHROME` (env)
  or the CLI flag `--chrome <path>` uses an existing Chrome/Chromium instead.
  Old versions are removed after a successful upgrade. Platforms: macOS
  arm64/x64, Windows x64, Linux x64.
- **CDP client**: `chromiumoxide` (async, tokio) or an equivalent, the
  builder's choice.
- **Per viewport × theme**: a fresh browser context with
  - the viewport and device scale factor (`dpr`),
  - mobile and touch emulation when `mobile` is on and width < 768,
  - emulated media `prefers-color-scheme` = theme and
    `prefers-reduced-motion: reduce`,
  - certificate errors ignored (self-signed certificates of local test sites),
  - user cookies set before navigation for every origin in the run,
  - the user's localStorage key set to the theme value by an init script, when
    configured.
- **Per page**: navigate (wait for `load`, `timeout`), warn on HTTP ≥ 400,
  inject the hide CSS (built-in cookie-banner list plus the user's selectors),
  then run the settle steps from `shoot.mjs` unchanged:
  1. lazy images → eager,
  2. step-scroll down,
  3. network idle (max 15 s),
  4. images and fonts loaded (max 10 s),
  5. step-scroll back up,
  6. `scroll` event,
  7. wait 800 ms + `wait`.

  After that, pin inner scrollers, and capture the full page (content size from
  layout metrics, `captureBeyondViewport`) as PNG.
- The in-page JavaScript (settle, pin scrollers, hide CSS) lives as `.js`/`.css`
  assets embedded with `include_str!`, copied from `shoot.mjs`.
- **Events**: `start{total,out}`, `browser-download{received,total}`,
  `shot`, `ok`, `warn`, `error`, `end{total,done,failed,out,aborted}`. Same
  shapes as today, serialised with serde for the GUI.
- **Cancellation**: a cancellation token is checked between shots. The
  in-flight page is closed and the browser shut down cleanly.
- **Generalised site-specific behaviour**: the hard-coded `site-theme` localStorage key,
  the `intro_seen=1` cookie and the `[x-data="toTop"]` selector are removed
  from the defaults. They become the settings `storageThemeKey`, `cookies` and
  `hide`. The docs show an "Example sites" preset, and it ships as an
  importable example file in `examples/`. The generic banner and back-to-top
  selectors stay built in.

### Settings, presets and collections

```jsonc
// Settings — everything except the URLs
{ "sizes": ["1520x949","390x774"], "themes": ["light","dark"], "dpr": 1,
  "mobile": true, "hide": ["#chat-widget"], "cookies": [{"name":"intro_seen","value":"1"}],
  "storageThemeKey": "site-theme", "wait": 0, "timeout": 60000, "out": "~/Pictures/Shotix" }
```

- **Preset** = name + Settings.
- **Collection** = name + URLs + either its own Settings ("save settings with
  it" ticked) or a link to a preset (unticked). A preset change then applies to
  every collection linked to it.
- **Library**: `<config_dir>/dev.noix.shotix/library.json` holds presets,
  collections, the size list ("presets" chips), the working state, the
  language, the update-check toggle and the dismissed update version. It is
  versioned (`"schema": 1`) and migrated forward on load. A corrupt file is
  moved aside (`library.json.broken-<timestamp>`), never silently dropped.
- **Working state**: the GUI always edits a working copy (URLs + Settings).
  "● Modified" shows when it differs from the selected collection's URLs and
  effective settings. Saving opens the dialog from the mockup (name, "save
  settings with it"). With the box unticked, only the URLs are saved, and
  setting changes stay unsaved unless saved as a preset.
- **Export/import** *(my call)*: one exchange format, `*.shotix.json`, with
  `"schema": 1` and `"kind": "collection" | "preset"`. A collection file is
  always self-contained (effective Settings embedded, linked preset name
  noted). A preset file holds name + Settings. Importing a collection whose
  preset name already exists asks whether to link it or keep its own
  settings; importing a preset with an existing name asks to replace or keep
  both. `examples/example.shotix.json` is a preset file. The output folder
  (`out`) is machine-specific and not exchanged, just like the browser path:
  exports omit it, and an import uses the importer's default folder.
- **CLI**: `shotix <url|urls.txt>... [flags]` keeps today's flags (`--sizes`,
  `--widths`, `--height`, `--dpr`, `--theme`, `--out`, `--mobile`, `--hide`,
  `--wait`, `--timeout`) and adds `--cookie name=value` (repeatable),
  `--storage-theme-key`, `--chrome`, `--collection <file|name>`,
  `--preset <name|file>` (a library name or a `kind: preset` file, so a fresh
  CI machine needs no library) and `--json` (events as NDJSON). Without
  `--collection`/`--preset` the CLI uses fixed defaults, never the GUI's
  working state, so scripted runs are reproducible. Explicit flags override
  collection and preset values. The exit code is 1 when any shot failed.

### GUI (src/, src-tauri/)

Built from the approved mockup: screenshots of every state in
`docs/specs/assets/*.png`, the throwaway mockup source in
`docs/specs/assets/gui-mock-src/` (reference only, not production code):

- **Header**: mark + "Shotix", language select (Deutsch, English, Polski,
  Français).
- **Collection bar**: select, "● Modified", Save, `⋯` menu (new, save as,
  rename, duplicate, import, export, delete).
- **Main**: URLs textarea + "Load list …" (.txt), size chips (toggle, remove,
  "+ custom" with `WxH` validation), colour scheme (Light / Dark / Both).
- **"Advanced settings"** (collapsed by default): preset select + "Save …",
  pixel density, extra wait, mobile switch, hide selectors, cookies,
  localStorage key, output folder + "Choose …", "Check for updates" switch,
  and **Browser**: "Built-in" / "Own browser". Own browser shows a path field
  with "Choose …", prefilled with the first Chrome, Chromium or Edge found in
  the standard install locations of the platform. The path is validated by
  starting the binary with `--version` and the result is shown under the field,
  for example "Google Chrome 131.0…" or an error. While "Own browser" is set
  and valid, no download happens and the first-run box does not appear. This
  is a machine setting kept in the library, never part of presets,
  collections or exported files, because paths differ per machine. Order of
  precedence: CLI `--chrome` > `SHOTIX_CHROME` > the app setting (which the
  CLI also reads from the library) > the built-in browser.
- **Run**: primary button with ⌘↵ / Ctrl+↵, which becomes Cancel while
  running. Then a progress bar, "n of m · page · width · theme", "Open
  folder", and a ✓/✗ list. Clicking an ✓ row reveals the file.
- **First run**: browser set-up box with MB progress; the Run button stays
  disabled until it is ready.
- **Update notice**: brix `UpdateNotice` with labels overridden to "Version X
  is out / You are on Y / Download". Download opens the release page.
- Validation messages as today (no URL, invalid URL, no size, no theme).
- Window: fixed width ~460 px, height fits content (as today's `/api/fit`).
  Single instance: a second launch focuses the window. Closing the window
  quits. Follows the system light/dark mode.
- Fixes from the mockup review: keycaps visible in the Run button, the colour
  scheme choice full width.
- Native integrations through Tauri plugins: dialog (folder, files), opener
  (reveal/open), single-instance, os-locale.

### Update check

- `GET https://api.github.com/repos/NoiXdev/shotix/releases/latest`
  (unauthenticated, `User-Agent: Shotix/<version>`), on start and every 24 h
  while open. Prereleases are ignored (`latest` excludes them). Versions are
  compared as semver. Failures are silent.
- The notice shows once per new version until dismissed; dismissal is stored
  per version. The switch in Advanced settings turns the check off (on by
  default). The CLI never checks.

### Brand

`brand/` mirrors the Hortix brand folder: the mark redrawn as SVG from the
`icon.icns` motif, a mono variant, a wordmark in JetBrains Mono ExtraBold
(tracking −0.045em, outlined) with the final `x` in the Shotix red, lockups,
a README banner, and the app icon. App icons for all platforms are generated
with `tauri icon` from the 1024 px tile. The accent red is taken from the
existing icon. The GUI keeps the brix `noix` theme; the red is brand only.

## Repository and CI

- **Root files**: `LICENSE` (MIT, © NoiXdev), `README.md` (public, no tech
  stack: what it does, install via Homebrew/DMG/Windows/Linux, SmartScreen
  note, CLI quick start, links to docs), `CONTRIBUTING.md` (stack, setup,
  gates, commit rules), `SECURITY.md`, `CHANGELOG.md` (generated by the
  release workflow), `THIRD-PARTY-NOTICES.md` (generated), `CLAUDE.md`,
  `.gitignore`, `.editorconfig`, `examples/example.shotix.json`.
- **`.github/`**: `ISSUE_TEMPLATE/{bug_report,feature_request}.yml` +
  `config.yml` (links to docs and security), `pull_request_template.md`,
  `dependabot.yml` (cargo, npm, github-actions), modelled on mac-commander and
  Radarix.
- **`ci.yml`** (push to main, PRs):
  - frontend: `vue-tsc`, eslint, prettier check, vitest;
  - Rust: `fmt --check`, `clippy -D warnings`, `cargo test` (unit) for the
    workspace;
  - capture integration tests on Linux with chrome-headless-shell;
  - licence gate: `cargo deny check licenses advisories bans` plus an npm
    licence allow-list check, and a check that `THIRD-PARTY-NOTICES.md` is
    current. **Policy (decided by the user)**: allow MIT, Apache-2.0
    (incl. WITH LLVM-exception), BSD-2-Clause, BSD-3-Clause, ISC, Zlib,
    Unicode-3.0 / Unicode-DFS-2016, 0BSD, CC0-1.0, BSL-1.0 and **MPL-2.0**
    (file-level copyleft, compatible with shipping Shotix under MIT).
    GPL, LGPL, AGPL, SSPL and unlicensed packages are denied; any further
    exception needs a written justification in `deny.toml`;
  - commitlint on PR commits;
  - a Tauri build smoke test on macOS and Windows.
- **`release.yml`**: `workflow_dispatch` (bump, prerelease id, dry run) → the
  shared `create_tauri_changelog_version_release.yaml` with
  `secrets: inherit`, platforms `macos,windows,linux`, product name Shotix.
  Then dispatch `bump.yml` in `NoiXdev/homebrew-tap` with the DMG checksum
  (only for final releases), as Radarix does. Announce through the shared
  workflow.
- **Homebrew cask** `Casks/shotix.rb` prepared locally in `homebrew-tap` on a
  local branch: app + `binary`, `zap` for the config and data dirs including
  the downloaded browser.

## Testing

- **shotix-core unit tests** (Rust): size, width and theme parsing; URL
  collection (bare host → https, `.txt` lists, `#` comments); file naming and
  slugs; settings merge order (collection/preset → flags); library load, save
  and migration, plus the corrupt-file path; collection/preset linking; export
  and import round-trip; semver compare and update-notice state; Chrome for
  Testing platform and URL selection and version pinning; cookie parsing.
  Target: ≥ 90 % line coverage on everything that does not drive the browser
  (`cargo llvm-cov`, reported in CI).
- **Capture integration tests** (Rust, real chrome-headless-shell, local
  fixture site served from the test): lazy images loaded; `data-reveal`
  visible; a cookie banner hidden; user `hide` selectors applied; a horizontal
  scroller keeps its position; dark versus light via `prefers-color-scheme`
  and via the localStorage key; cookie present before load; image height
  equals document height × dpr; mobile emulation below 768; HTTP 404 gives a
  warning; a timeout gives an error and the run continues; cancel stops after
  the current shot.
- **CLI tests**: flag parsing, `--collection`/`--preset` resolution,
  `--json` event stream, exit codes.
- **Frontend tests** (vitest + @vue/test-utils, Tauri `invoke` mocked): each
  mockup state renders; validation messages; chip add/remove; the modified
  indicator and the save dialog with both box states; import conflict prompt;
  update-notice show and dismiss; language switch; **i18n parity** (all four
  catalogues have exactly the same keys, no empty strings).
- **Parity check (manual, documented in the plan)**: run old and new tool on
  two local test sites of CMS-based websites, compare the images side by side before the first
  release.

## Documentation and website

All prepared locally in the existing repos, each on a fresh local branch from
`main` (`docs/shotix`, `feat/shotix`). No commits and no pushes until the user
asks. `noix-docs` currently sits on `docs/brix-functions` with untracked
files; leave them alone.

- **noix-docs** `src/content/docs/shotix/` (user documentation in English
  like every other product there, structure as radarix):
  - `getting-started/installation`, `getting-started/first-screenshots`;
  - `guide/collections-and-presets`, `guide/options` (every setting explained,
    including cookies and the localStorage key, with the example preset),
    `guide/command-line`, `guide/updates`;
  - `reference/faq`, `reference/changelog`;
  - plus the sidebar and index entries the site needs.
- **noix.dev** `src/content/projects/{de,en}/shotix.md` in the Radarix format:
  tagline, summary, audience, platforms, FAQ, keywords, alternatives (for
  example browser devtools full-page capture, Playwright scripts), and brand
  assets under `public/` the way the other projects do it. A launch blog post
  (DE/EN) is optional and left to the builder.
- Public texts follow the no-tech-stack rule.

## Left to the builder

- CDP crate choice, async layout, crate-internal module structure.
- How the sidecar CLI is built for the universal macOS target.
- Exact Chrome for Testing version pin and the download/extract
  implementation (including checksum or size verification).
- Exact window sizing behaviour on Windows and Linux.
- Fixture-site design for the integration tests.
- Wording of user docs and website copy, within the rules above.
