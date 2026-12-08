# Shotix release checklist

What the automated gates cannot verify before the first public release: the
checks that need a person, another operating system or the first run of the
release workflow. Each item says how to check it and what to do with the
result. Work through the three sections in order, and tick an item once it
has been checked on the build that is about to ship.

Collected from the Plan 1, Plan 2 and Plan 3 reviews.

**Where the test builds come from.** A release dry run builds every platform
but keeps none of the bundles. For the checks below that need an installer,
run the **Package** workflow (`.github/workflows/package.yml`: Actions ›
Package › Run workflow, from the branch to check) and download its artifacts:
`shotix-macos-universal` (DMG), `shotix-windows-x64` (NSIS installer) and
`shotix-linux-x64` (`.deb`, `.rpm`, AppImage). They are unsigned and carry the
version in `package.json`.

## 1. Before dispatching the first release

Everything here must be settled before Shotix goes public.

### Repository and licences

1. [ ] **The customer's name in the public repository.** The spec makes
   `examples/example.shotix.json` the documented example preset, so it names a
   customer's site. The customer (example, its CMS and local sites) is also
   named in the tests that read the example (`crates/shotix-cli/src/args.rs`,
   `crates/shotix-core/src/exchange.rs`, `crates/shotix-core/src/settings.rs`)
   and throughout `docs/specs/` (the design spec and the GUI mock under
   `docs/specs/assets/`) and `docs/plans/` (Plans 1, 3 and 4, the parity
   report, this checklist). Decide whether a neutral example (say,
   `example.shotix.json` with placeholder selectors) replaces it, whether
   the specs and plans are published as they are, reworded, or kept out of
   the public history, and update the README and CLI docs to match.
   `git grep -ilw -e example -e CMS -e local` lists what is left.
2. [ ] **Licence texts in the installers.** `THIRD-PARTY-NOTICES.md` is a
   table of name, version and licence; it has no licence texts or copyright
   lines, and only the CLI archives carry it. The DMG, the Windows installer
   and the Linux packages carry no notices at all, while MIT, BSD and
   Apache-2.0 normally ask for the licence text and copyright notice in
   binary redistributions. Recommendation: generate the full texts with a
   generator (a cargo-about-style tool for the crates, the packages' own
   licence files for npm), ship that file in every installer through
   `bundle.resources` in `src-tauri/tauri.conf.json`, and link it from the
   About window or the README. Whether the current table is enough is a
   legal decision for the maintainer.
3. [ ] **Remove the "local only" note.** At publication, delete the line
   *Local only until asked: no pushes, no repository creation.* from
   `CLAUDE.md`.

### The app on macOS

4. [ ] **Acceptance M1–M5.** Follow *Manual checks* in
   `docs/plans/2026-12-08-app-acceptance.md` on a debug bundle
   (`npm run tauri build -- --debug --bundles app`):
   M1 close button during a run, M2 Dock Quit during a run, M3 edit then ⌘Q,
   M4 window fits its content, M5 visual parity with the mockups. Record the
   results in that file.
5. [ ] **Localised menu and panels.** Switch the UI language (header, top
   right) to each of de, pl and fr: every item of the app menu (Shotix, File,
   Edit, View, Window, Help) follows. Then set macOS to German (System
   Settings › General › Language & Region), relaunch, and open *Load list…*
   and *Advanced settings › Output folder › Choose…*: the panels are German.
   `CFBundleLocalizations` is in the bundle's plist
   (`plutil -p Shotix.app/Contents/Info.plist`); this checks that macOS uses
   it.
6. [ ] **Polish and French wording (native speakers).** A native speaker of
   each language reads the whole UI (every panel, dialog, error and the
   progress texts, `src/locales/pl.ts` and `fr.ts`) and the app menu in that
   language, against what macOS itself says in its own menus (Hide Others,
   Show All, Enter Full Screen, Minimize, Zoom). The de and en wording was
   checked against macOS; pl and fr were not. Fix the catalogues and
   `src-tauri/tests/fixtures/menu-labels.json` together.
7. [ ] **Parity on a second site.** The spec asks for parity with `shoot.mjs`
   on two sites; `docs/plans/2026-12-08-parity-report.md` covers one. Repeat
   its procedure on a second, unrelated public site, both widths and themes,
   and add the results to the report. Any difference beyond anti-aliasing is
   a bug to fix before the release.
8. [ ] **Universal macOS sidecar.** Open the Package workflow's
   `shotix-macos-universal` DMG and copy Shotix out of it. The app is
   unsigned and downloaded, so clear the quarantine first:
   `xattr -dr com.apple.quarantine Shotix.app`. Then
   `lipo -info Shotix.app/Contents/MacOS/shotix` reports `x86_64 arm64`, and
   `Shotix.app/Contents/MacOS/shotix --version` runs natively and under
   `arch -x86_64`.
9. [ ] **DMG name.** The Package workflow's DMG is named
   `Shotix_<version>_universal.dmg`, as the cask's `url` expects; the release
   builds it the same way. If the name differs, fix the cask before the tap
   branch is merged (step 22).

### Windows (the Package workflow's `shotix-windows-x64` installer)

10. [ ] **Browser version read.** *Advanced settings › Browser › Own
    browser* with an installed Chrome or Edge shows its version.
    `chrome.exe --version` prints nothing on Windows, so `probe_version`
    reports "printed no version": decide whether to read the version another
    way (file version resource) or word the UI so that no version is shown,
    then fix before the release.
11. [ ] **Exit kill via `taskkill`.** Start a run with *Extra wait* 5000 ms
    and close the window during it. Task Manager shows no
    `chrome-headless-shell.exe` afterwards, and no `shotix-profile-*` folder
    is left in `%TEMP%`. Repeat with *End task* on Shotix in Task Manager
    (the exit backstop, `BrowserProcesses::kill_all`).
12. [ ] **Icon margin.** The `.ico` keeps the 100 px margin of the macOS
    icon, so the icon looks small in the taskbar, Start menu and Explorer.
    Compare with other apps; if it is too small, render a tighter Windows
    source.
13. [ ] **SmartScreen.** The installer is not code-signed, so SmartScreen
    warns on the first launch (*More info › Run anyway*). Check that the
    README's note matches what Windows actually shows, wording included.
14. [ ] **File names.** A run of `http://[::1]:<port>/` against a local
    server writes `---1--<port>_home_<width>_<theme>.png` (IPv6 hosts may not
    put `[`, `]` or `:` into Windows file names).

### Linux (the Package workflow's `shotix-linux-x64` packages)

15. [ ] **AppArmor and the browser sandbox (Ubuntu ≥ 23.10).** Ubuntu
    restricts unprivileged user namespaces through AppArmor
    (`sysctl kernel.apparmor_restrict_unprivileged_userns` is `1`), which the
    browser's sandbox may need. On Ubuntu 24.04, install the `.deb` and the
    AppImage, download the built-in browser and take a screenshot. If the
    browser fails to start ("No usable sandbox"), decide on a remedy, for
    example an AppArmor profile shipped with the package or a documented
    step. **No `--no-sandbox` fallback** without evidence that nothing else
    works: it removes a security boundary for every page the browser opens.
16. [ ] **AppImage launch.** The AppImage starts on a clean Ubuntu 22.04 and
    24.04 (`chmod +x`, double-click and from a terminal), downloads the
    browser and takes a screenshot.
17. [ ] **Icon margin.** As on Windows: the PNGs keep the macOS margin;
    check the dock and the application grid.

### Release workflow, signing and the tap

18. [ ] **First dry run from main.** Run *Release* with `dry_run: true` from
    main once the branch is merged. Every platform builds; nothing is
    committed, tagged or uploaded.

    About a dry run from another branch: only the shared workflow's
    `prepare` job checks out main (it computes the version and the
    changelog). The app build jobs check out the dispatched ref and set
    main's next version on it; this repository's CLI archive jobs build the
    branch as it is, so their archives carry `package.json`'s version. A
    dry run uploads nothing either way; the bundles to test come from the
    Package workflow.
19. [ ] **CLI tarball on ubuntu-22.04.** The Linux CLI archive is built on
    ubuntu-22.04 (glibc 2.35) to match the shared workflow's Linux build. If
    the shared workflow moves its Linux build to a newer runner, move the
    CLI job with it, and the other way round.
20. [ ] **Apple signing and notarisation secrets.** The shared workflow
    signs and notarises when `MACOS_CERTIFICATE`,
    `MACOS_CERTIFICATE_PASSWORD`, `APPLE_API_KEY`, `APPLE_API_KEY_ID` and
    `APPLE_API_ISSUER` reach it (`secrets: inherit`). Check that the
    organisation secrets, and `TAP_TOKEN`, are visible to the repository.
    Without the certificate the DMG is unsigned and the Homebrew bump skips
    itself with a warning.
21. [ ] **Windows is unsigned.** Confirm that this is still intended for the
    first release (SmartScreen, step 13); signing needs a certificate and
    changes to the shared workflow.
22. [ ] **Merge the cask, last.** `Casks/shotix.rb` (tap branch
    `feat/shotix-cask`) carries the placeholders `version "0.1.0"` and a
    quoted `sha256` of 64 zeros: the tap's `bump.yml` rewrites only a quoted
    checksum, so the placeholder must stay a string (`:no_check` makes the
    bump fail). Version 0.1.0 is never released, so merge the tap branch
    into the tap's main **just before** the dispatch in section 2, not
    earlier: until the bump lands, `brew install --cask noixdev/tap/shotix`
    points at a release that does not exist.

## 2. Dispatch

1. [ ] **Dispatch the release.** From main: Actions › Release › Run
   workflow, with the bump and, for a final release, an empty
   `prerelease_id`. Only a final release with a signed DMG bumps the cask.
2. [ ] **A platform job fails.** The GitHub release is published before the
   builds finish, so a failed platform build leaves the release without that
   platform's assets. For a transient failure (runner, network), open the
   run and use *Re-run failed jobs*: the builds upload to the same release,
   and the CLI archive and Homebrew jobs follow. A failure that repeats on a
   re-run is a bug: fix it on main and release the next patch version.
3. [ ] **The tap's bump ran.** Check the tap's **Actions** run (*Bump*), not
   only Shotix's `homebrew` job: that job only dispatches, so it is green
   even when the bump fails. The run must be green and the tap's main must
   have a commit `chore(shotix): <version>` with the DMG's checksum. If the
   run failed, or never started, bump it by hand with a token that may
   dispatch workflows in the tap. Take the version without the `v`, and the
   checksum of the released DMG (download it from the release, then
   `shasum -a 256 Shotix_<version>_universal.dmg`):

   ```sh
   gh workflow run bump.yml --repo NoiXdev/homebrew-tap \
     -f kind=cask -f name=shotix \
     -f version=<version> -f sha256=<sha256 of the DMG>
   ```

   Then check the new *Bump* run the same way.

## 3. After the release

1. [ ] **DMG name.** The release asset is `Shotix_<version>_universal.dmg`,
   as the cask's `url` expects. The bump downloads that url before it
   commits, so a wrong name fails the bump and leaves the tap unchanged.
2. [ ] **Signed and notarised.** Download the released DMG and check it with
   `spctl -a -vv -t install Shotix_<version>_universal.dmg` and
   `xcrun stapler validate Shotix_<version>_universal.dmg`.
3. [ ] **Universal sidecar, released.** Repeat section 1, step 8 on the
   released DMG (no `xattr` needed if it is signed and notarised).
4. [ ] **`brew audit`.** After the bump: `brew audit --cask --online shotix`
   and `brew style --cask shotix` in the tap are clean.
5. [ ] **Install and zap on a real machine.** `brew install --cask
   noixdev/tap/shotix`, launch, download the browser, take a screenshot,
   check that `shotix --version` works from a new shell. Then
   `brew uninstall --zap --cask shotix` and check that every path in the
   cask's `zap trash:` list is gone, and that nothing else of Shotix is left
   in `~/Library` (`find ~/Library -iname '*shotix*'`).
6. [ ] **Windows installer only (NSIS), and prereleases.**
   `src-tauri/tauri.windows.conf.json` limits Windows to the NSIS installer,
   because the MSI bundler rejects prerelease versions such as
   `1.1.0-beta.1`. The release, and the first prerelease if there is one,
   shows a Windows `-setup.exe` among its assets, and its CLI archives and
   release job are green. There is no `.msi`; decide later whether
   administrators need one (it would need `bundle.windows.wix.version`).
7. [ ] **Versions.** The shared workflow bumps only `version` under each
   `[package]`, which is why every crate states its own version and CI runs
   `npm run versions:check`. After the first release all entries on main
   show the new version, and the CLI archives' `shotix --version` matches
   the tag (the archive job checks this). Optional: teach the shared action
   about `[workspace.package]`, then switch the crates back to
   `version.workspace = true`.
8. [ ] **User docs against the outcomes.** The user docs on
   <https://docs.noix.dev/shotix/> (source: `noix-docs`,
   `src/content/docs/shotix/`) were written before the release. Re-check
   these claims against what the items above found, and fix the docs where
   they no longer match:
   - *Collections and presets*: the sentence about the example preset in
     the repository's `examples` folder depends on the decision in
     section 1, step 1 (the example example).
   - *Options* and *Troubleshooting*: the advice for "No browser could be
     started from this path." with an own browser on Windows depends on how
     section 1, step 10 (`probe_version`) is resolved.
   - *Install*: the SmartScreen steps (section 1, step 13) and the Linux
     install steps for the `.deb`, `.rpm` and AppImage (steps 15 and 16).
   - *Install*: the page has no Gatekeeper note, which assumes a signed and
     notarised DMG (section 3, step 2). Add one if the DMG ships unsigned.
   - *Install*, *Updates*: `brew install --cask noixdev/tap/shotix` and
     `brew upgrade --cask shotix` work only once the cask is merged and
     bumped (section 1, step 22; section 2, step 3).
   - *Command line*: the GitHub Actions example (archive URL, version,
     browser download on `ubuntu-22.04`) is untested; run it once against
     the release.
   - *Install*, *Command line*: where the `shotix` command lives after
     installing the app on Windows and Linux ("next to the app"); state the
     real path once it is known.
