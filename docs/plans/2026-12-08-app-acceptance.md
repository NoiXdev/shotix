# Shotix app acceptance walkthrough

Date: 2026-12-08 · Plan 2, Task 7 · Branch `feat/shotix-v1`

## Result

The debug bundle builds, ships both binaries and runs end to end. Thirteen
checks pass automated against the real app window. They cover all items of
the acceptance list from the first-run download to the second launch, and
quitting with ⌘Q during a run. The walk found two defects, both fixed
test-first:

- `c24e256 fix(app): fit the window to its content below the title bar`.
  The window was 32 pt too short, so the bottom of the content (half the
  *Take screenshots* button and the padding below it) was cut off and a
  17 pt scroll bar narrowed the page to 443 pt.
- `fee543a fix(app): show the new name of a renamed collection or preset`.
  After a rename, the select still showed the old name.

Five checks are left to do by hand (about a minute each, see
[Manual checks](#manual-checks)). The session's screen locked part way
through. After that no automation could reach the window, and window
screenshots never worked.

| Outcome | Count |
|---|---|
| PASS (automated) | 13 |
| FAIL (automated) | 0 open; 2 found and fixed |
| Manual | 5 (M1–M4 are also covered by tests) |

## Setup

| | |
|---|---|
| Host | macOS 27.2.1 (26B131), arm64. Built-in Retina display plus a 4K display |
| Build | `npm run tauri build -- --debug --bundles app` |
| Bundle | `target/debug/bundle/macos/Shotix.app` (91.9 MiB) |
| `SHOTIX_HOME` | `$H = /private/tmp/claude-501/s/542388317719/scratchpad/task7/home1`, not durable (scratchpad) (fresh, `config/library.json` written by hand: URL `https://example.com/`, sizes `1520x949` and `390x774`, both themes, output folder in the scratchpad) |
| Launch | `open --env SHOTIX_HOME=$H --stdout … --stderr … Shotix.app` |

Scratchpad root below: `$S = /private/tmp/claude-501/s/542388317719/scratchpad/task7`.
**Every `$S/…`, `$H/…` and scratchpad path in this record is not durable
(scratchpad):** it is evidence of this session only, may be gone after a
reboot or cleanup, and no PNG from it is committed.

### How the window was driven

No headless driver exists for WKWebView, so the walk drove the real window
through the macOS accessibility API instead. The test-only tools live in
`$S/tools/` (not durable, scratchpad) and are not committed:

- `ax.swift`: dumps the AX tree, presses buttons, focuses fields and reads
  values.
- `menubar.swift`: lists and presses menu bar items.

Keys were posted to the app's process only (`CGEvent.postToPid`), with no
global mouse moves. In one case, while the app was frontmost, a single
Return went through the HID tap to confirm a file panel.

- The process already had Accessibility and Post Event access, checked with
  `AXIsProcessTrustedWithOptions(prompt: false)` and
  `CGPreflightPostEventAccess()`. Nothing prompted.
- The web view publishes its DOM tree to AX only after a system-wide AX hit
  test (`AXUIElementCopyElementAtPosition` on the system-wide element). From
  then on, buttons, checkboxes, radio groups, text fields, dialogs and
  menus were all reachable.
- ⌘↵ posted to the process reaches the page's shortcut handler. Menu key
  equivalents (⌘A, ⌘⇧G) posted that way do not reach the app, so menu items
  were pressed through AX: Quit Shotix is the same menu item that ⌘Q
  triggers. Fields were cleared with Backspace.

### What could not be automated

- **Screenshots.** `screencapture -x -o -l <id>` and `screencapture -x -R …`
  failed with "could not create image from window/rect". A ScreenCaptureKit
  capture failed with `SCStreamErrorDomain -3811`, although
  `CGPreflightScreenCaptureAccess()` returned true. No permission dialog was
  opened. This record therefore has no real-window screenshots. Step 3
  instead relies on AX geometry and the earlier mocked-IPC side-by-sides.
- **AppleScript quit** (`tell application id "dev.noix.shotix" to quit`).
  The prompt-free check `AEDeterminePermissionToAutomateTarget(…, 'aevt',
  'quit', askUserIfNeeded: false)` did not return within 15 s, so it could
  not confirm that the Apple Event goes through without a consent dialog.
  It was not sent. System Events was never used.
- **After about 19:45 the screen was locked** (`CGSSessionScreenIsLocked =
  1`, loginwindow frontmost). From then on the app returned no AX windows:
  `AXWindows` held a bare application element, and window activation and
  hit tests failed. Posted keys still reached the page and AX menu presses
  still worked, but the window close button, File › Close Window and every
  field edit did not. The checks left open by this are listed as Manual.

## Results

### Step 1 and Step 4: bundle and sidecar: PASS (automated)

```
$ npm run tauri build -- --debug --bundles app
    Finished 1 bundle at:
        /Users/noidee/_dev/shotix/target/debug/bundle/macos/Shotix.app (91.93 MiB)
$ ls Shotix.app/Contents/MacOS
shotix  shotix-app        (both Mach-O 64-bit executable arm64)
$ Shotix.app/Contents/MacOS/shotix --version
shotix 0.1.0
```

The same holds for the rebuild with both fixes.

### Acceptance list

| # | Check | Outcome | Evidence |
|---|---|---|---|
| 1 | First-run download box | PASS (automated). The box itself is covered by tests | The first launch with an empty `$H/data` downloaded Chrome for Testing to `$H/data/browser/158.0.8127.107/chrome-headless-shell-mac-arm64/` (206 MB, complete in about 2 s, nothing outside `$SHOTIX_HOME`). It was too fast to catch the box in the AX tree. The box and its progress: `BrowserSetupBox.test.ts` › *shows the download in MB with a progress bar*, *a failure shows the reason and offers a retry*; `run.test.ts` › *sets up the browser, showing the download*; `App.test.ts` › *run disabled while setup*, *setup_error_offers_retry* |
| 2 | Capture `https://example.com/`, 2 sizes × both themes | PASS (automated) | ⌘↵ posted to the app. Up to 4 `chrome-headless-shell` processes ran during the run, none afterwards. The AX tree showed `4 of 4 images done` and four ✓ rows (Home page · 1520/390 · Light/Dark). `$S/out1/` (not durable, scratchpad) holds `example.com_home_{1520,390}_{light,dark}.png`: the 1520 ones are 1520×949, the 390 ones 390×881 (full page). `example.com_home_390_dark.png` is dark. No new `shotix-profile-*` in `$TMPDIR` |
| 3 | Open folder | PASS (automated) | Pressing *Open folder* opened a Finder window titled `out1` (Finder's AX windows). The test closed it again |
| 4 | Collection save with and without settings | PASS (automated) | *Save* with "Save settings with it" ticked (the default here) gave `With settings` with its own `settings` (3 sizes). *Save as…* with the box unticked gave `settings: null, presetId: "standard"`. The rename found defect B (below) |
| 5 | Preset save, switch and delete | PASS (automated) | 2×, then *Save…* with "Save as a new preset" ticked gave preset `Retina` (dpr 2.0), selected. Switching to `Standard` set the working dpr back to 1.0. *Delete* asked `Delete “Retina”? This cannot be undone.`; after confirming, `presets == ["Standard"]` and the select shows *own settings* |
| 6 | Export → import with a conflict | PASS (automated) | Export through the native save sheet (default name `Linked.shotix.json`) wrote `kind: collection`, `presetName: "Standard"` and no `out`. Importing it showed `A collection called “Linked” already exists.` with *Replace* and *Keep both*. *Keep both* added `Linked (2)` with the default output folder, then asked *Discard unsaved changes?* (the working copy was modified); after *Discard* it was selected. The temporary file in `~/Documents` was moved or removed right away |
| 7 | Language switch to each of the four | PASS (automated) | en → de → pl → fr → en. Each time the labels changed (`Sprache`/`Größen`/`Screenshots machen ⌘ + ↵`; `Język`/`Rozmiary`; `Langue`/`Tailles`), `library.language` was saved, and the app menu's Quit item was renamed (`Shotix beenden`, `Zakończ Shotix`, `Quitter Shotix`, `Quit Shotix`) |
| 8 | Own browser with the detected Chrome | PASS (automated) | *Own browser* filled in `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome` and showed `Found: Google Chrome 158.0.8127.108`; `library.browser = {mode: custom, …}`. A run made 4 of 4 images in `$S/out2` (not durable, scratchpad), with 10 processes holding a `shotix-profile` command line during the run and none afterwards. No new profile directory remained |
| 9 | Cancel mid-run | PASS (automated) | With Extra wait set to 5000 ms, the run was cancelled at `1 of 4`. Within 1 s there were 0 `chrome-headless-shell` processes; the status read `Cancelled · 0 of 4 images done`; no files and no new profile were left |
| 10 | A second launch focuses the window | PASS (automated) | Finder frontmost, then `open -n …Shotix.app`: front = Shotix pid 42372, one process. Running `shotix-app` directly exited 0, with the same result. With the window minimized, `open -n` brought it back (`AXMinimized` 1 → 0) |
| 11 | Quitting during a run leaves no `chrome-headless-shell` | ⌘Q path PASS (automated); close button and AppleScript quit Manual | See [Quit paths](#quit-paths) |

### Quit paths

Each check started a run with ⌘↵ and Extra wait 5000 ms. The checks
afterwards were `pgrep -fl chrome-headless-shell`, `pgrep -f shotix-app`,
and `ls -d $TMPDIR/shotix-profile-*` compared with the list from before the
walk. That list held five profile directories from earlier sessions
(13:37–14:59), which the walk did not touch.

| Path | Outcome | Evidence |
|---|---|---|
| ⌘Q (*Quit Shotix* menu item, `QUIT_ID` → `close_main`) during a run | PASS (automated) | Before: 4 `chrome-headless-shell`, 2 of 4 files. 0.5 s after the press: app gone, 0 `chrome-headless-shell`, no new profile directory. The profile that existed during the run (`shotix-profile-Mj1Gxc`) was gone |
| Window close button during a run | Manual (the screen was locked) | File › Close Window, pressed through AX while the screen was locked, did nothing (no key window), so the run ran on. Covered by tests: `commands::tests::close_during_run_cancels`, `tests::close_request_leaves_the_front_end_time_to_save`, `tests::quit_waits_for_a_save_in_progress`; `App.test.ts` › *saves pending changes before the window closes* |
| AppleScript `quit` (`terminate:`, as Quit in the Dock; hits the `RunEvent::Exit` backstop) | Manual | Not sent, see above. Covered by tests: `commands::tests::forced_exit_during_run_kills_the_browser` |

### Library persistence

Every edit of the walk reached `library.json` within the 400 ms debounce,
checked by reading the file after each step. The file survived both quits.
After a relaunch the app loaded it (`fit_window` asked for the open Advanced
section's height straight away).

The important case, an edit followed at once by ⌘Q, is **Manual**. When the
screen locked, edits through AX stopped working. Covered by tests:
`App.test.ts` › *saves pending changes before the window closes*;
`library.test.ts` › *flush waits for a save already on its way*;
`commands::tests::exit_waits_for_a_save_in_progress`; `lib.rs`
`tests::quit_waits_for_a_save_in_progress`.

## Step 3: comparison with the mockup

There are no real-window screenshots (see above). The comparison has two
parts.

**Real window, by AX geometry.** The first launch, idle state, window
460 × 571 pt:

| Element | Frame (pt) |
|---|---|
| Window | y 172, h 571 |
| Visible web view (`AXScrollArea`) | y 204, 460 × 539 |
| `<main>` | 443 × 572 |
| *Take screenshots* button | y 715–756 (the web view ends at 743) |
| Vertical `AXScrollBar` | 17 pt wide |

With Advanced open it was the same: window 1080, visible 1048, `<main>`
1080.

**Defect A (fixed in `c24e256`).** Tauri's `TitleBarStyle::Visible` gives
the window a full-size content view (`tauri-runtime-wry` 2.13,
`with_fullsize_content_view(true)`). The inner size therefore includes the
title bar, which covers the top 32 pt of the web view. `fit_window` set the
inner height to the content height, so the last 32 pt were hidden and a
legacy scroll bar appeared. An instrumented build confirmed this:
`inner = outer = 600`, `window.innerHeight = 568`.

The fix: the front end sends `window.innerHeight` along with the content
height, and the backend adds `inner − viewport` (never negative, capped at
1100) to it. Tests: `commands::tests::the_window_grows_by_what_covers_the_web_view`;
`App.test.ts` › *the window height follows the content*. It is not yet seen
in the real window; see Manual check M4.

**Defect B (fixed in `fee543a`).** After *Rename…* the collection select
still read `With settingsLinked` while `library.json` already said
`Linked`. Saving a preset in place under a new name has the same flaw.
reka-ui's `SelectValue` copies the option's text when it is chosen. The
triggers now render the selected name themselves. Tests:
`CollectionBar.test.ts` › *rename, duplicate and delete* (checks the
trigger); `AdvancedSettings.test.ts` › *saving the selected preset under a
new name shows the new name*.

**Look.** The idle, Advanced, running, done and save-dialog screens and
their colours were compared with `docs/specs/assets/*.png` in light and
dark in Tasks 5 and 6. Those comparisons rendered the same front end in a
browser with mocked IPC (not durable, scratchpad; the PNGs are not
committed):

- `/private/tmp/claude-501/s/542388317719/scratchpad/task5/side-{1-idle,1b-modified,1c-save,2-more,7-pl}-{light,dark}.png`
- `/private/tmp/claude-501/s/542388317719/scratchpad/task6/side-by-side-{running,done,setup,update}-{light,dark}.png`

Defect A affected only the real window, which is why the browser
comparisons could not show it.

**Visual parity in the real window is not verified** by this walk: it
needs screenshots or eyes on the window. It is Manual check M5.

## Manual checks

Each check takes about a minute. The exception is the very first launch in
a fresh `SHOTIX_HOME`: it first downloads the built-in browser, **about
206 MB**, once per `SHOTIX_HOME`. Use one fresh `SHOTIX_HOME` for all
checks, so that your own library stays untouched and the download happens
only once. Launch through `open`, so that macOS knows this instance by its
bundle id:

```sh
APP=~/_dev/shotix/target/debug/bundle/macos/Shotix.app
export SHOTIX_HOME=$(mktemp -d)
open --env SHOTIX_HOME="$SHOTIX_HOME" "$APP"
```

The UI starts in the system language. The labels below are the English
ones; the language menu at the top right switches.

**A run long enough to interrupt.** In a fresh `SHOTIX_HOME` the app
defaults already give 4 images per URL: sizes *1520 × 949* and *390 × 774*
are selected (the chip list also holds *1920 × 1080*, unselected), and the
colour scheme is *Both*. Only these need setting:

1. Wait until the browser set-up box has gone (first launch only).
2. Enter `https://example.com/` as the URL.
3. Set *Advanced settings › Extra wait (ms)* to `5000`, so each image
   takes at least 5 s.
4. Set *Advanced settings › Output folder* to a temporary folder, for
   example `/tmp/shotix-check` (the default is `~/Pictures/Shotix`).

Before each check, note `ls -d $TMPDIR/shotix-profile-*`.

- **M1, close button during a run.**
  1. Press ⌘↵.
  2. While the progress reads `1 of 4`, click the window's red close
     button.

  Expected:
  - The app ends within about 1 s.
  - `pgrep -fl chrome-headless-shell` prints nothing.
  - No new `shotix-profile-*` directory is in `$TMPDIR`.
- **M2, Dock Quit during a run.**
  1. Relaunch with the `open` line above.
  2. Press ⌘↵.
  3. During the run, right-click Shotix in the Dock › *Quit*.

  Expected: as M1, within about 3 s (the `RunEvent::Exit` backstop waits
  at most 2.5 s, then kills the browser).

  Optional alternative, same code path:
  `osascript -e 'tell application id "dev.noix.shotix" to quit'`.
  **Warning:** the first time, macOS asks whether your terminal may
  control Shotix. This Automation consent prompt is remembered under
  System Settings › Privacy & Security › Automation. Use the Dock if you
  don't want that.
- **M3, edit then ⌘Q at once.**
  1. Relaunch.
  2. Click the *1920 × 1080* chip under *Sizes*. It is one of the three
     default chips (checked in `Library::default_for`,
     `crates/shotix-core/src/library.rs`).
  3. Press ⌘Q immediately, well under half a second later.
  4. Relaunch with the same `SHOTIX_HOME`.

  Expected:
  - *1920 × 1080* is still selected.
  - `$SHOTIX_HOME/config/library.json` lists `"1920x1080"` under
    `working.settings.sizes`.
- **M4, window fits its content.** Look at the bottom edge on the idle
  screen, then again with *Advanced settings* open.

  Expected:
  - The *Take screenshots ⌘ + ↵* button is fully visible and there is no
    scroll bar.
  - The page's bottom padding (20 px in its CSS) should show below the
    button.
  - With Advanced open, the window stops at its 1100 pt cap and only then
    scrolls.
- **M5, visual parity with the mockup.** In the real window, set macOS to
  light mode, then to dark mode (System Settings › Appearance; the app
  follows it). Compare each screen with its mockup in `docs/specs/assets/`:

  | Screen | How to reach it | Light | Dark |
  |---|---|---|---|
  | Idle | Launch, enter a URL | `1-idle-light.png` | `1-idle-dark.png` |
  | Advanced | Open *Advanced settings* | `2-more-light.png` | `2-more-dark.png` |
  | Running | Press ⌘↵ (with the 5000 ms wait) | `3-running-light.png` | `3-running-dark.png` |
  | Done | Let the run finish | `4-done-light.png` | `4-done-dark.png` |
  | Save dialog | Change a size, press *Save* in the collection bar | `1c-save-light.png` | `1c-save-dark.png` |

  Expected: the same layout, spacing, colours and controls. Some text
  differs on purpose:
  - The mockup shows a German UI with sample collection names and URLs.
  - The app's header says *Shotix*.

  Note anything else.

- **M6 — Job subfolder and always on top** (Plan 5)
  1. Load a collection, keep *Subfolder for each run* on, run twice. Expected:
     two folders `<collection> YYYY-MM-DD HH-MM-SS` in the output folder;
     *Open folder* opens the run's own folder.
  2. Start a run and cancel it while the browser is still starting. Expected:
     no new empty folder.
  3. Turn on *Keep window on top*, click another app. Expected: Shotix stays
     above it. Press *Choose…* for the output folder. Expected: the dialog
     shows above Shotix. Repeat step 3 on Windows and Linux (test builds).
  4. Relaunch. Expected: the window is on top again.
  5. Retake the docs image of the advanced settings
     (`noix-docs` `src/assets/shotix/`) so it shows both new switches.

Afterwards: `rm -rf "$SHOTIX_HOME" /tmp/shotix-check`.

## Known limitations

- A relaunch within about 5 s of closing the window, while the old process
  is still shutting down (cancelling a run, waiting for a save), is
  swallowed by the single-instance check: the old process takes the launch
  and opens no window. Launch the app again once the old process has exited.

## Observations

- After *Save as…* without settings, the working settings keep whatever
  differed from the linked preset, so *Modified* shows straight after the
  save. Kept as is: it is truthful. Since the final-review fixes the save
  dialog says so when the box is unticked and settings differ.
- When an imported collection's name exists *and* its `presetName` matches
  an existing preset, the walk saw only the name conflict being offered.
  Fixed after the walk: the import now asks about the preset link as a
  second step.
- The app menu's About, Services and Hide items (and File, Edit, Window and
  the native file panels) are still in English. Only Quit follows the UI
  language. Localising them is planned for the release work (Plan 3).
- At one point in the walk the colour scheme switched to *Dark* and the
  window moved. The walk had not pressed or moved anything there, so the
  person at the machine probably did. The walk set *Both* again.
