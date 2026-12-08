# Shotix release checklist

What the automated gates cannot verify before the first public release: the
checks that need a person, another operating system or the first run of the
release workflow. Each item says how to check it and what to do with the
result. Tick an item once it has been checked on the build that is about to
ship.

Collected from the Plan 1, Plan 2 and Plan 3 reviews (see
`.superpowers/sdd/2026-12-08-shotix-plan-3-repo-release/progress.md`).

## Before the first release

### The app on macOS

- [ ] **Acceptance M1–M5.** Follow *Manual checks* in
  `docs/plans/2026-12-08-app-acceptance.md` on a debug bundle
  (`npm run tauri build -- --debug --bundles app`):
  M1 close button during a run, M2 Dock Quit during a run, M3 edit then ⌘Q,
  M4 window fits its content, M5 visual parity with the mockups. Record the
  results in that file.
- [ ] **Localised menu and panels.** Switch the UI language (header, top
  right) to each of de, pl and fr: every item of the app menu (Shotix, File,
  Edit, View, Window, Help) follows. Then set macOS to German (System
  Settings › General › Language & Region), relaunch, and open *Load list…*
  and *Advanced settings › Output folder › Choose…*: the panels are German.
  `CFBundleLocalizations` is in the bundle's plist
  (`plutil -p Shotix.app/Contents/Info.plist`); this checks that macOS uses it.
- [ ] **Parity on a second site.** The spec asks for parity with `shoot.mjs`
  on two sites; `docs/plans/2026-12-08-parity-report.md` covers one. Repeat
  its procedure on a second, unrelated public site, both widths and themes,
  and add the results to the report. Any difference beyond anti-aliasing is
  a bug to fix before the release.

### Windows (first Windows build, from the release workflow's dry run)

- [ ] **Browser version read.** *Advanced settings › Browser › Own browser*
  with an installed Chrome or Edge shows its version. `chrome.exe --version`
  prints nothing on Windows, so `probe_version` reports "printed no version":
  decide whether to read the version another way (file version resource) or
  word the UI so that no version is shown, then fix before the release.
- [ ] **Exit kill via `taskkill`.** Start a run with *Extra wait* 5000 ms and
  close the window during it. Task Manager shows no
  `chrome-headless-shell.exe` afterwards, and no `shotix-profile-*` folder
  is left in `%TEMP%`. Repeat with *End task* on Shotix in Task Manager
  (the exit backstop, `BrowserProcesses::kill_all`).
- [ ] **Icon margin.** The `.ico` keeps the 100 px margin of the macOS icon,
  so the icon looks small in the taskbar, Start menu and Explorer. Compare
  with other apps; if it is too small, render a tighter Windows source.
- [ ] **SmartScreen.** The installer is not code-signed, so SmartScreen warns
  on the first launch (*More info › Run anyway*). Check that the README's
  note matches what Windows actually shows, wording included.
- [ ] **File names.** A run of `http://[::1]:<port>/` against a local server
  writes `---1--<port>_home_<width>_<theme>.png` (IPv6 hosts may not put
  `[`, `]` or `:` into Windows file names).

### Linux

- [ ] **AppArmor and the browser sandbox (Ubuntu ≥ 23.10).** Ubuntu
  restricts unprivileged user namespaces through AppArmor
  (`sysctl kernel.apparmor_restrict_unprivileged_userns` is `1`), which the
  browser's sandbox may need. On Ubuntu 24.04, install the `.deb` and the
  AppImage, download the built-in browser and take a screenshot. If the
  browser fails to start ("No usable sandbox"), decide on a remedy, for
  example an AppArmor profile shipped with the package or a documented
  step. **No `--no-sandbox` fallback** without evidence that nothing else
  works: it removes a security boundary for every page the browser opens.
- [ ] **AppImage launch.** The AppImage starts on a clean Ubuntu 22.04 and
  24.04 (`chmod +x`, double-click and from a terminal), downloads the
  browser and takes a screenshot.
- [ ] **Icon margin.** As on Windows: the PNGs keep the macOS margin; check
  the dock and the application grid.

### Release workflow (`release.yml`)

- [ ] **First dry run from main.** Run *Release* with `dry_run: true` from
  main once the branch is merged. Every platform builds; nothing is
  committed, tagged or uploaded.
- [ ] **A dry run from another branch rehearses only part of it.** The
  shared workflow's `prepare` job checks out main, so a dry run from a
  feature branch builds main's code for the app, and only this repository's
  own jobs (CLI archives) use the branch. Rely on the dry run from main.
- [ ] **CLI tarball on ubuntu-22.04.** The Linux CLI archive is built on
  ubuntu-22.04 (glibc 2.35) to match the shared workflow's Linux build. If
  the shared workflow moves its Linux build to a newer runner, move the CLI
  job with it, and the other way round.
- [ ] **Universal macOS sidecar.** In the dry run's macOS DMG,
  `lipo -info Shotix.app/Contents/MacOS/shotix` reports `x86_64 arm64`, and
  `shotix --version` runs natively and under `arch -x86_64`.
- [ ] **DMG name.** The release asset is `Shotix_<version>_universal.dmg`,
  as the cask's `url` expects. If the name differs, fix the cask before the
  first bump.
- [ ] **Versions.** The shared workflow bumps only `version` under each
  `[package]`, which is why every crate states its own version and CI runs
  `npm run versions:check`. After the first release all entries show the
  new version. Optional: teach the shared action about
  `[workspace.package]`, then switch the crates back to
  `version.workspace = true`.

### Signing

- [ ] **Apple signing and notarisation secrets.** The shared workflow signs
  and notarises when `MACOS_CERTIFICATE`, `MACOS_CERTIFICATE_PASSWORD`,
  `APPLE_API_KEY`, `APPLE_API_KEY_ID` and `APPLE_API_ISSUER` reach it
  (`secrets: inherit`). Check that the organisation secrets are visible to
  the repository, then check the released DMG with
  `spctl -a -vv -t install Shotix_<version>_universal.dmg` and
  `xcrun stapler validate`. Without the certificate the DMG is unsigned and
  the Homebrew bump skips itself with a warning.
- [ ] **Windows is unsigned.** Confirm that this is still intended for the
  first release (SmartScreen, above); signing needs a certificate and
  changes to the shared workflow.

### Homebrew

- [ ] **Cask version and checksum.** `Casks/shotix.rb` in the tap carries a
  placeholder version and `sha256 :no_check`. The first signed final
  release's `homebrew` job dispatches the tap's bump, which sets both.
  Check the tap's commit afterwards.
- [ ] **`brew audit`.** After that bump: `brew audit --cask --online shotix`
  and `brew style --cask shotix` in the tap are clean.
- [ ] **Install and zap on a real machine.** `brew install --cask
  noixdev/tap/shotix`, launch, download the browser, take a screenshot,
  check that `shotix --version` works from a new shell. Then
  `brew uninstall --zap --cask shotix` and check that every path in the
  cask's `zap trash:` list is gone, and that nothing else of Shotix is left
  in `~/Library` (`find ~/Library -iname '*shotix*'`).

### Repository

- [ ] **`examples/example.shotix.json`.** The spec makes it the documented
  example preset, so it names a customer's site in a public repository.
  Before going public, decide whether a neutral example (say,
  `example.shotix.json` with placeholder selectors) replaces it, and update
  the spec, README and CLI docs with it.
- [ ] **Remove the "local only" note.** At publication, delete the line
  *Local only until asked: no pushes, no repository creation.* from
  `CLAUDE.md`.
