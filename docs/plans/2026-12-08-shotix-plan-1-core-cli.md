# Shotix Plan 1 — Capture core and CLI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Cargo workspace with `shotix-core` (capture engine, settings/library/exchange model, browser provisioning, update check) and the `shotix` CLI, producing the same screenshots as `~/_dev/screenshot-app/shoot.mjs`.

**Architecture:** `shotix-core` is a library with no UI dependencies. It drives Chrome for Testing *chrome-headless-shell* over CDP via `chromiumoxide`, and runs the in-page scripts from `shoot.mjs` verbatim as embedded assets. `shotix-cli` is a thin `clap` front end. Plan 2 adds the desktop app on the same core.

**Tech Stack:** Rust 1.99 (edition 2024), tokio, chromiumoxide 0.9, clap 4, serde/serde_json, url, reqwest 0.13 (rustls), zip, semver, dirs, tokio-util (CancellationToken); dev: axum (fixture server), image, tempfile, assert_cmd, predicates.

**Spec:** `docs/specs/2026-12-08-shotix-design.md`

## Global Constraints

- Repo root `~/_dev/shotix`. Everything stays local: no GitHub repo, no push. **Commit steps run only once the user has explicitly asked for commits.** Until then, end each task with `git add -A && git status` (the repo is `git init`ed in Task 1) so the reviewer can diff with `git diff --cached`.
- Conventional commits; footer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Code, comments and identifiers in English.
- `~/_dev/screenshot-app` is the read-only reference. Copy from it, never edit it.
- File names: `<host>_<path-slug>_<width>_<theme>.png`, home slug `home`. The slug is the path with leading and trailing `/` trimmed, non-`[a-z0-9]` runs → `-`, trimmed `-`, lowercase.
- CLI defaults (no collection or preset): sizes `1520x949,390x774`, height `900`, dpr `1`, theme `light`, out `./shots`, mobile off, wait `0`, timeout `60000`.
- Chrome for Testing pin: `158.0.8127.107`. Platforms `mac-arm64`, `mac-x64`, `linux64`, `linux-arm64`, `win64`. URL: `https://storage.googleapis.com/chrome-for-testing-public/{version}/{platform}/chrome-headless-shell-{platform}.zip`.
- App identity dirs: config `dirs::config_dir()/dev.noix.shotix/`, data `dirs::data_dir()/dev.noix.shotix/`. Tauri's `app_config_dir()` and `app_data_dir()` resolve to the same paths.
- Update endpoint `https://api.github.com/repos/NoiXdev/shotix/releases/latest`, header `User-Agent: Shotix/<version>`.
- Browser precedence: `--chrome` > `SHOTIX_CHROME` > library `browser` setting > built-in download.
- No customer-specific value is hard-coded anywhere in `crates/`. Site-specific example values live only in `examples/example.shotix.json`.
- Licence policy for new dependencies: MIT, Apache-2.0 (incl. WITH LLVM-exception), BSD-2/3-Clause, ISC, Zlib, Unicode-3.0/Unicode-DFS-2016, 0BSD, CC0-1.0, BSL-1.0, MPL-2.0. Never GPL, LGPL, AGPL or SSPL.

## Review Focus

1. **Infinite-scroll pages** (scrollHeight keeps growing): settling must stop after at most 60 s of scrolling or 50 000 CSS px, then capture. It must never hang. Test: `capture_stops_on_infinite_scroll` (Task 7).
2. **Two URLs that map to the same file name** in one run (`/a/b` and `/a-b`): the second must not silently overwrite the first; it gets `-2` before `.png`. Test: `file_names_deduplicate_within_run` (Task 2).
3. **Interrupted or corrupt browser download**: nothing half-extracted may count as installed; the next run downloads again. Test: `truncated_download_is_not_installed` (Task 5).
4. **One invalid user hide selector** (for example `#`): the built-in banner hiding and the user's other selectors must still apply. Each selector becomes its own CSS rule. Test: `invalid_selector_does_not_disable_others` (Task 7).
5. **URL list files with CRLF line endings, a UTF-8 BOM or surrounding whitespace** (exported from Excel or Windows): read cleanly. Test: `url_file_handles_crlf_and_bom` (Task 2).

---

## File Structure

```
Cargo.toml                         workspace (members crates/*, later src-tauri)
rust-toolchain.toml                channel = "1.99"
crates/shotix-core/
  Cargo.toml
  src/lib.rs                       pub mod re-exports
  src/settings.rs                  Viewport, Theme, Cookie, Settings, parsers
  src/urls.rs                      collect_urls, file_name, FileNamer
  src/library.rs                   Library, Preset, Collection, Working, BrowserChoice, load/save
  src/exchange.rs                  ExchangeFile (kind collection|preset), export/import
  src/paths.rs                     config_dir(), data_dir(), library_path(), browser_root()
  src/browser.rs                   Platform, CfT download/extract, resolve, probe, detect
  src/update.rs                    Release, is_newer, should_notify, fetch_latest
  src/events.rs                    Event enum (serde tag "type")
  src/engine/mod.rs                shoot()
  src/engine/page.rs               per-page steps over CDP
  src/engine/network_idle.rs       in-flight request tracker
  src/engine/assets/hide.css       from shoot.mjs HIDE_CSS minus the site-specific selector
  src/engine/assets/settle_down.js, settle_wait.js, settle_up.js, pin_scroll.js,
                    freeze_animations.js, theme_storage.js
  tests/fixtures/*.html            fixture site
  tests/support/mod.rs             fixture server + browser helper
  tests/capture.rs                 integration tests (real browser)
crates/shotix-cli/
  Cargo.toml                       [[bin]] name = "shotix"
  src/main.rs                      clap Args → Job, runs shoot, exit code
  src/args.rs                      Args struct + into_job()
  tests/cli.rs                     assert_cmd tests
examples/example.shotix.json
```

---

### Task 1: Workspace skeleton

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `.gitignore`, `crates/shotix-core/{Cargo.toml,src/lib.rs}`, `crates/shotix-cli/{Cargo.toml,src/main.rs}`

**Interfaces:**
- Produces: crates `shotix-core` (lib name `shotix_core`) and `shotix-cli` (bin `shotix`), both `version = "0.1.0"`. Workspace `[workspace.package]` carries `version`, `edition = "2024"`, `license = "MIT"`, `repository = "https://github.com/NoiXdev/shotix"`; the crates inherit with `.workspace = true`. Shared deps go in `[workspace.dependencies]`.

- [ ] **Step 1:** `git init -b main` in `~/_dev/shotix` (the folder already holds `docs/`). `.gitignore`: `/target`, `node_modules`, `/dist`, `src-tauri/binaries/`, `src-tauri/gen/`, `.DS_Store`, `*.log`, `/shots`.
- [ ] **Step 2:** Write the workspace and crate manifests. `lib.rs` declares empty modules `settings urls library exchange paths browser update events engine`. `main.rs` prints `shotix <version>`.
- [ ] **Step 3:** Run `cargo build --workspace && cargo run -p shotix-cli`. Expected: builds, prints `shotix 0.1.0`.
- [ ] **Step 4:** `git add -A && git status`. Commit only if approved: `chore: scaffold cargo workspace`.

### Task 2: Settings, URLs and file names

**Files:**
- Create: `crates/shotix-core/src/settings.rs`, `src/urls.rs`
- Test: unit tests in the same files (`#[cfg(test)] mod tests`)

**Interfaces:**
- Produces:
  - `#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)] #[serde(rename_all="lowercase")] enum Theme { Light, Dark }`
  - `struct Viewport { width: u32, height: u32 }`
  - `struct Cookie { name: String, value: String }`
  - `#[serde(rename_all="camelCase", default)] struct Settings { sizes: Vec<String>, themes: Vec<Theme>, dpr: f64, mobile: bool, hide: Vec<String>, cookies: Vec<Cookie>, storage_theme_key: Option<String>, wait: u64, timeout: u64, out: PathBuf }`
  - `impl Default for Settings` = the CLI defaults from Global Constraints.
  - `Settings::gui_default(pictures_dir: &Path) -> Settings`: themes `[Light, Dark]`, mobile `true`, out `pictures_dir/Shotix`, the rest as default.
  - `Settings::viewports(&self) -> Result<Vec<Viewport>, SettingsError>`
  - `parse_size(s: &str) -> Result<Viewport, SettingsError>`: accepts `WxH`, `W×H`, `W*H`, case-insensitive, spaces allowed, both > 0.
  - `parse_cookie(s: &str) -> Result<Cookie, SettingsError>` (`name=value`, the value may contain `=`) and `parse_cookie_list(s: &str) -> Result<Vec<Cookie>, SettingsError>` (`;`- or newline-separated, blanks skipped).
  - `collect_urls(inputs: &[String]) -> Result<Vec<Url>, UrlError>`: `http(s)://…` as is; an existing file → lines (BOM stripped, CRLF ok, trimmed, blank and `#` lines skipped); otherwise `https://{input}`.
  - `slug(url: &Url) -> String`, `file_name(url: &Url, width: u32, theme: Theme) -> String`
  - `struct FileNamer` with `fn name(&mut self, url: &Url, width: u32, theme: Theme) -> String`, which deduplicates within a run (`…_light.png`, `…_light-2.png`, …).
  - `SettingsError`, `UrlError` via `thiserror`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn parse_size_variants() {
    assert_eq!(parse_size("1520x949").unwrap(), Viewport { width: 1520, height: 949 });
    assert_eq!(parse_size(" 390 × 774 ").unwrap(), Viewport { width: 390, height: 774 });
    assert_eq!(parse_size("1280*800").unwrap(), Viewport { width: 1280, height: 800 });
    assert!(parse_size("0x900").is_err()); assert!(parse_size("wide").is_err());
}
#[test] fn cookie_parsing() {
    assert_eq!(parse_cookie("intro_seen=1").unwrap(), Cookie { name: "intro_seen".into(), value: "1".into() });
    assert_eq!(parse_cookie("t=a=b").unwrap().value, "a=b");
    assert_eq!(parse_cookie_list("a=1; b=2\nc=3").unwrap().len(), 3);
    assert!(parse_cookie("novalue").is_err());
}
#[test] fn file_name_matches_shoot_mjs() {
    let u = Url::parse("https://www.example.com/").unwrap();
    assert_eq!(file_name(&u, 1520, Theme::Light), "www.example.com_home_1520_light.png");
    let u = Url::parse("https://a.test/Über/Team%20A/?q=1").unwrap();
    assert_eq!(file_name(&u, 390, Theme::Dark), "a.test_c3-9cber-team-20a_390_dark.png");
}
#[test] fn file_names_deduplicate_within_run() {
    let mut n = FileNamer::default();
    let a = n.name(&Url::parse("https://x.test/a/b").unwrap(), 390, Theme::Light);
    let b = n.name(&Url::parse("https://x.test/a-b").unwrap(), 390, Theme::Light);
    assert_eq!(a, "x.test_a-b_390_light.png"); assert_eq!(b, "x.test_a-b_390_light-2.png");
}
#[test] fn url_file_handles_crlf_and_bom() {
    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), "\u{feff}https://a.test/\r\n# c\r\n\r\n  b.test/x  \r\n").unwrap();
    let urls = collect_urls(&[f.path().to_string_lossy().into()]).unwrap();
    assert_eq!(urls.iter().map(|u| u.as_str()).collect::<Vec<_>>(), ["https://a.test/", "https://b.test/x"]);
}
#[test] fn settings_json_round_trip_uses_camel_case() {
    let s = Settings { storage_theme_key: Some("site-theme".into()), ..Settings::default() };
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["storageThemeKey"], "site-theme"); assert_eq!(v["themes"][0], "light");
    assert_eq!(serde_json::from_value::<Settings>(serde_json::json!({})).unwrap(), Settings::default());
}
```

The expected `Über` slug follows the JS: `URL.pathname` is percent-encoded (`/%C3%9Cber/Team%20A/`), and the regex then lowercases it to `c3-9cber-team-20a`. Confirm with `node -e` against `shoot.mjs`'s `fileName` before trusting the value.

- [ ] **Step 2:** Run `cargo test -p shotix-core`. Expected: FAIL (items not defined).
- [ ] **Step 3:** Implement the items listed under Produces.
- [ ] **Step 4:** Run `cargo test -p shotix-core`. Expected: all pass.
- [ ] **Step 5:** Stage; commit if approved: `feat(core): settings, url collection and file naming`.

### Task 3: Library model and persistence

**Files:**
- Create: `crates/shotix-core/src/library.rs`, `src/paths.rs`

**Interfaces:**
- Consumes: `Settings` (Task 2).
- Produces (`#[serde(rename_all="camelCase")]` throughout):
  - `struct Preset { id: String, name: String, settings: Settings }`
  - `struct Collection { id: String, name: String, urls: Vec<String>, settings: Option<Settings>, preset_id: Option<String> }`
  - `struct Working { collection_id: Option<String>, preset_id: Option<String>, urls: String, settings: Settings }`
  - `#[serde(tag="mode", rename_all="lowercase")] enum BrowserChoice { Builtin, Custom { path: PathBuf } }` (default `Builtin`)
  - `struct Library { schema: u32 /* = 1 */, presets: Vec<Preset>, collections: Vec<Collection>, size_chips: Vec<String>, working: Working, language: Option<String>, update_check: bool, dismissed_update: Option<String>, browser: BrowserChoice }`. Default: `size_chips = ["1520x949","390x774","1920x1080"]`, `update_check = true`, one preset `{id:"standard", name:"Standard", settings: gui_default}`, working uses that preset.
  - `pub const LIBRARY_SCHEMA: u32 = 1;`
  - `enum LoadOutcome { Fresh, Loaded, Recovered { moved_to: PathBuf }, TooNew { found: u32 } }`
  - `Library::load(path: &Path, pictures_dir: &Path) -> (Library, LoadOutcome)`: missing → default + `Fresh`. Unparsable → rename to `library.json.broken-<unix_ts>`, default + `Recovered`. `schema > LIBRARY_SCHEMA` → default + `TooNew`; the caller must then not save (Plan 2 shows a notice).
  - `Library::save(&self, path: &Path) -> io::Result<()>`: atomic (write `library.json.tmp`, fsync, rename), creates the parent dir.
  - `Library::effective_settings(&self, c: &Collection) -> Settings`: own settings, else the linked preset's, else `presets[0]`'s.
  - `Library::find_preset_by_name(&self, name: &str) -> Option<&Preset>`, `find_collection_by_name`.
  - `Library::delete_preset(&mut self, id: &str)`: collections linked to it get a copy of its settings as their own (`settings = Some(..)`, `preset_id = None`). The last preset cannot be deleted (`Err(LibraryError::LastPreset)`).
  - `paths::config_dir() -> PathBuf`, `data_dir()`, `library_path()`, `browser_root()` (= `data_dir()/browser`). Each honours the env override `SHOTIX_HOME` (both dirs become `$SHOTIX_HOME/{config,data}`) for tests.

- [ ] **Step 1: Write the failing tests:** `load_missing_gives_default` (outcome `Fresh`, one preset "Standard"); `save_then_load_round_trips`; `corrupt_file_is_moved_aside` (write `{oops`, load → `Recovered`, the broken file exists, the original path is gone); `newer_schema_is_not_loaded` (`{"schema":2}` → `TooNew{found:2}`); `effective_settings_prefers_own_then_preset`; `deleting_linked_preset_copies_settings_into_collections`; `last_preset_cannot_be_deleted`; `save_is_atomic_no_tmp_left`.
- [ ] **Step 2:** Run `cargo test -p shotix-core library`. Expected: FAIL.
- [ ] **Step 3:** Implement as specified. Generate ids with `uuid` v4 through a `Library::new_id()` helper.
- [ ] **Step 4:** Run `cargo test -p shotix-core`. Expected: PASS.
- [ ] **Step 5:** Stage; commit if approved: `feat(core): library model with atomic, versioned persistence`.

### Task 4: Exchange files

**Files:**
- Create: `crates/shotix-core/src/exchange.rs`, `examples/example.shotix.json`

**Interfaces:**
- Consumes: `Library`, `Preset`, `Collection`, `Settings`.
- Produces:
  - `#[serde(tag="kind", rename_all="lowercase")] enum ExchangeBody { Collection { name: String, urls: Vec<String>, settings: Settings, preset_name: Option<String> }, Preset { name: String, settings: Settings } }`
  - `struct ExchangeFile { schema: u32 /*1*/, #[serde(flatten)] body: ExchangeBody }`
  - `export_collection(lib: &Library, id: &str) -> Option<ExchangeFile>`: settings = `effective_settings`, `preset_name` = linked preset's name.
  - `export_preset(lib: &Library, id: &str) -> Option<ExchangeFile>`
  - `read_exchange(path: &Path) -> Result<ExchangeFile, ExchangeError>`: rejects `schema > 1` with `ExchangeError::TooNew`.
  - `write_exchange(path: &Path, f: &ExchangeFile) -> io::Result<()>` (pretty JSON, trailing newline).
  - `enum Conflict { None, PresetNameExists { preset_id: String }, CollectionNameExists { collection_id: String } }`
  - `check_import(lib: &Library, f: &ExchangeFile) -> Conflict`
  - `enum ImportChoice { LinkToExistingPreset, KeepOwnSettings, Replace, KeepBoth }`
  - `apply_import(lib: &mut Library, f: ExchangeFile, choice: ImportChoice) -> String /* new or replaced id */`. KeepBoth appends ` (2)`, ` (3)` … to the name.
- `examples/example.shotix.json`: `{"schema":1,"kind":"preset","name":"Example sites","settings":{"cookies":[{"name":"intro_seen","value":"1"}],"storageThemeKey":"site-theme","hide":["[x-data=\"toTop\"]"],"themes":["light","dark"],"mobile":true}}`

- [ ] **Step 1: Write the failing tests:** `collection_export_is_self_contained` (linked collection → `settings` equals the preset's, `preset_name` set); `preset_round_trip_through_file`; `example_file_parses_as_preset` (reads `../../examples/example.shotix.json` via `env!("CARGO_MANIFEST_DIR")`); `import_conflicts_detected`; `import_link_to_existing_preset_drops_own_settings`; `import_keep_both_renames`; `newer_schema_rejected`.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** Implement. **Step 4:** Run `cargo test -p shotix-core`; expect PASS.
- [ ] **Step 5:** Stage; commit if approved: `feat(core): shotix.json exchange format for collections and presets`.

### Task 5: Browser provisioning

**Files:**
- Create: `crates/shotix-core/src/browser.rs`

**Interfaces:**
- Consumes: `paths::browser_root()`, `BrowserChoice`.
- Produces:
  - `pub const CHROME_VERSION: &str = "158.0.8127.107";`
  - `enum Platform { MacArm64, MacX64, Linux64, LinuxArm64, Win64 }` with `fn current() -> Option<Platform>`, `fn cft_name(&self) -> &'static str` (`"mac-arm64"` …), `fn executable(&self) -> PathBuf` (`chrome-headless-shell-{p}/chrome-headless-shell[.exe]`).
  - `fn download_url(base: &str, version: &str, p: Platform) -> String`, where `base` defaults to `"https://storage.googleapis.com/chrome-for-testing-public"`.
  - `struct Progress { received: u64, total: Option<u64> }`
  - `async fn ensure_builtin(root: &Path, base: &str, on_progress: impl Fn(Progress) + Send + Sync, cancel: &CancellationToken) -> Result<PathBuf, BrowserError>`:
    - If `root/{version}/{executable}` exists, return it.
    - Otherwise stream into `root/.download-{version}.zip`, and fail if bytes ≠ Content-Length.
    - Extract into `root/.staging-{version}/`; on Unix set `0o755` on the executable; if the zip is corrupt, delete the staging dir and the zip and return `Err`.
    - Rename staging → `root/{version}`, then delete other version dirs and leftover `.download-*`/`.staging-*`.
  - `enum BrowserSource { Path(PathBuf), Builtin }`
  - `fn resolve(cli: Option<PathBuf>, env: Option<OsString>, choice: &BrowserChoice) -> BrowserSource` (precedence from Global Constraints).
  - `async fn probe_version(path: &Path) -> Result<String, BrowserError>`: runs `<path> --version` with a 10 s timeout and returns the trimmed stdout, e.g. `"Google Chrome 158.0.8127.107"`.
  - `fn detect_installed() -> Vec<PathBuf>`: existing ones of
    - macOS: `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`, `…/Chromium.app/Contents/MacOS/Chromium`, `…/Microsoft Edge.app/Contents/MacOS/Microsoft Edge`, plus the same under `~/Applications`;
    - Windows: `%ProgramFiles%`, `%ProgramFiles(x86)%` and `%LocalAppData%` + `Google\Chrome\Application\chrome.exe` / `Microsoft\Edge\Application\msedge.exe`;
    - Linux: `which` of `google-chrome`, `google-chrome-stable`, `chromium`, `chromium-browser`, `microsoft-edge`.

- [ ] **Step 1: Write the failing tests.** They use a local `axum` server on `127.0.0.1:0` serving a tiny zip that contains `chrome-headless-shell-{p}/chrome-headless-shell` (a shell script that echoes a version):
  - `installs_and_reuses` (the second call does not hit the server; count requests);
  - `truncated_download_is_not_installed` (the server sends half the bytes with the full Content-Length → `Err`, no `root/{version}` dir; the next call with a good server succeeds);
  - `corrupt_zip_is_not_installed`;
  - `old_versions_are_removed`;
  - `resolve_precedence` (all four orders);
  - `download_url_format` (exact string for `mac-arm64` with the pinned version);
  - `cancel_stops_download`.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** Implement with `reqwest` streaming and `zip`. **Step 4:** Run `cargo test -p shotix-core browser`; expect PASS.
- [ ] **Step 5:** Stage; commit if approved: `feat(core): chrome-headless-shell provisioning with atomic install`.

### Task 6: Update check and events

**Files:**
- Create: `crates/shotix-core/src/update.rs`, `src/events.rs`

**Interfaces:**
- Produces:
  - `struct Release { version: String /* without v */, url: String /* html_url */ }`
  - `fn parse_latest(json: &str) -> Result<Release, UpdateError>`: reads `tag_name` and `html_url` and rejects `"prerelease": true` or `"draft": true`.
  - `fn is_newer(current: &str, candidate: &str) -> bool`: semver after stripping a leading `v`; candidates with a prerelease part → `false`; unparsable → `false`.
  - `fn should_notify(current: &str, latest: &Release, dismissed: Option<&str>, enabled: bool) -> bool`
  - `async fn fetch_latest(endpoint: &str, current_version: &str) -> Result<Release, UpdateError>` (10 s timeout).
  - `pub const LATEST_ENDPOINT: &str = "https://api.github.com/repos/NoiXdev/shotix/releases/latest";`
  - `events.rs`: `#[derive(Serialize, Clone, Debug, PartialEq)] #[serde(tag="type", rename_all="kebab-case", rename_all_fields="camelCase")] enum Event { Start { total: usize, out: PathBuf }, BrowserDownload { received: u64, total: Option<u64> }, Shot(ShotInfo), Ok(ShotInfo), Warn { #[serde(flatten)] shot: ShotInfo, message: String }, Error { #[serde(flatten)] shot: ShotInfo, message: String }, Fatal { message: String }, End(Summary) }`
  - `struct ShotInfo { url: String, width: u32, height: u32, theme: Theme, file: PathBuf, done: usize, total: usize }`
  - `struct Summary { total: usize, done: usize, failed: usize, out: PathBuf, aborted: bool }`

- [ ] **Step 1: Write the failing tests:**
  - `is_newer_cases`: `("1.2.1","v1.3.0")` true; `("1.3.0","1.3.0")` false; `("1.3.0","1.2.9")` false; `("1.2.0","1.3.0-beta.1")` false; `("1.2.0","garbage")` false.
  - `should_notify_respects_dismiss_and_toggle`.
  - `parse_latest_reads_tag_and_url`.
  - `fetch_latest_against_local_server` (axum; asserts the `User-Agent: Shotix/1.0.0` header).
  - `event_json_shape`: `serde_json::to_value(Event::Ok(..))` has `"type":"ok"`, `"url"`, `"done"`; `Event::BrowserDownload` has `"type":"browser-download"`.
- [ ] **Step 2–4:** Run, implement, run (`cargo test -p shotix-core update events`). Expected: PASS.
- [ ] **Step 5:** Stage; commit if approved: `feat(core): github release update check and event model`.

### Task 7: Capture engine

**Files:**
- Create: `crates/shotix-core/src/engine/{mod.rs,page.rs,network_idle.rs}`, `src/engine/assets/*`, `tests/support/mod.rs`, `tests/fixtures/*.html`, `tests/capture.rs`

**Interfaces:**
- Consumes: `Settings`, `Viewport`, `Theme`, `FileNamer`, `collect_urls`, `Event`, `ShotInfo`, `Summary`.
- Produces:
  - `struct Job { urls: Vec<Url>, settings: Settings }`
  - `async fn shoot(job: Job, browser: &Path, on_event: impl Fn(Event) + Send + Sync, cancel: CancellationToken) -> Result<Summary, EngineError>`
    - Returns `Err` only for run-level failures (the out dir cannot be created, the browser does not start), and emits `Event::Fatal` for them.
    - Per-shot failures become `Event::Error` and the run continues.
- Behaviour, with the order and timings from `shoot.mjs`:
  1. `create_dir_all(out)`, emit `Start`. Launch the browser headless with args `--hide-scrollbars`, `--ignore-certificate-errors`, `--mute-audio`.
  2. For each viewport, then each theme, until cancelled: a new browser context. Per page in that context:
     - `Emulation.setDeviceMetricsOverride{width,height,deviceScaleFactor:dpr,mobile}`;
     - when `mobile && width < 768`: `setTouchEmulationEnabled{enabled:true,maxTouchPoints:5}`; leave the user agent unchanged, as Playwright's `isMobile` does;
     - `setEmulatedMedia{features:[prefers-color-scheme=theme, prefers-reduced-motion=reduce]}`;
     - `Network.setCookies` for each user cookie on each distinct origin in the run (`url` = origin);
     - when `storage_theme_key` is set, `Page.addScriptToEvaluateOnNewDocument(theme_storage.js)` with the key and value.
  3. Navigate with timeout `settings.timeout`, wait for `load`. A main-document status ≥ 400 → `Warn{message:"HTTP {status}"}`.
  4. Inject `hide.css` plus one rule per user selector: `{sel} { display: none !important; }`.
  5. Run in order: `settle_down.js` (eager images and the step-scroll down), network idle (no request in flight for 500 ms, max 15 s), `settle_wait.js` (images and fonts, max 10 s), `settle_up.js`, then sleep `800 + wait` ms.
     - The scroll loops in the JS carry the Review Focus #1 cap: stop when the elapsed time exceeds 60 000 ms or y exceeds 50 000.
  6. `pin_scroll.js`, then `freeze_animations.js`: finite animations `finish()`, infinite `cancel()`.
  7. Full-page capture:
     - `Page.getLayoutMetrics` → `cssContentSize.height` (ceil);
     - `setDeviceMetricsOverride` with that height;
     - `Page.captureScreenshot{format:png, captureBeyondViewport:true, fromSurface:true}`;
     - write the file, restore the viewport.
  8. Close the page. Close the context after the URLs.
- Assets: copy the in-page bodies from `shoot.mjs` (`settle`, `pinInnerScroll`, `HIDE_CSS`) verbatim, except for removing the `[x-data="toTop"]` selector from `hide.css` and adding the cap. Each asset is an expression `(async (args) => { … })` that Rust calls with JSON args.

- [ ] **Step 1: Write the fixture site and test support.**
  - `support::serve()` starts axum on `127.0.0.1:0`, serving `tests/fixtures/` plus:
    - `/cookie-check`: a green page when the request carries `Cookie: intro=1`, otherwise red;
    - `/slow`: sleeps 5 s;
    - `/missing`: 404;
    - `/infinite`: a page whose script appends 2000 px every 100 ms when scrolled near the bottom;
    - `/img/red.png?delay=300`.
  - `support::browser()` = `ensure_builtin(target/test-browser, default base, …)`, unless `SHOTIX_TEST_CHROME` is set.
  - `support::pixel(png, x, y) -> [u8;3]` via `image`.
- [ ] **Step 2: Write the failing tests** in `tests/capture.rs`. Each runs `shoot` into a `tempdir` and asserts on the PNG:
  - `full_page_height_and_dpr`: `basic.html` (body 3000 px), dpr 2, viewport 400×600 → image 800×6000.
  - `dark_and_light_via_media`: `basic.html` is white in light and black in dark; pixel (10,10) per theme.
  - `lazy_image_loaded`: `lazy.html` with a `loading=lazy` red image at y=2500 → red pixel there.
  - `reveal_blocks_visible`: `reveal.html`, where `[data-reveal]` turns green via IntersectionObserver → green at its position.
  - `cookie_banner_hidden`: `banner.html`, red fixed `#CybotCookiebotDialog` at the top → pixel (10,10) not red.
  - `user_hide_applies` and `invalid_selector_does_not_disable_others`: hide `["#", ".promo"]` → `.promo` hidden and the banner still hidden.
  - `scroller_keeps_position`: `scroller.html`, stripes with scrollLeft set to 400 on load → the expected stripe colour.
  - `storage_theme_key_sets_theme`: `storage.html` reads `localStorage['site-theme']` → blue for dark.
  - `cookie_set_before_navigation`: `/cookie-check` → green.
  - `mobile_emulation_below_768`: `mobile.html` turns green when `matchMedia('(pointer: coarse)')` matches; width 390 with mobile → green; width 1000 → not green.
  - `http_404_warns`: event list contains a `Warn` with `"HTTP 404"`, and the file still exists.
  - `timeout_errors_and_continues`: urls `[/slow, basic.html]`, timeout 1000 → one `Error` and one `Ok`; `Summary{failed:1}`.
  - `cancel_stops_after_current_shot`: cancel on the first `Ok` → `Summary{aborted:true, done:1}`.
  - `capture_stops_on_infinite_scroll`: completes in under 90 s and produces a PNG.
  - `unwritable_out_dir_is_fatal`: out = a path under a read-only tempdir → `Err` and a `Fatal` event, with no browser launched (assert via a nonexistent browser path, so `Fatal` comes from the out dir first).
  - `file_names_follow_namer`: two URLs → the expected names.
- [ ] **Step 3:** Run `cargo test -p shotix-core --test capture -- --test-threads=1`. Expected: FAIL (`shoot` not defined).
- [ ] **Step 4:** Implement `engine/` as described.
- [ ] **Step 5:** Run the same command. Expected: all pass. The first run downloads the browser into `target/test-browser`.
- [ ] **Step 6:** Stage; commit if approved: `feat(core): cdp capture engine with shoot.mjs parity`.

### Task 8: CLI

**Files:**
- Create: `crates/shotix-cli/src/{main.rs,args.rs}`, `crates/shotix-cli/tests/cli.rs`

**Interfaces:**
- Consumes: everything above.
- Produces the `shotix` binary:
  - Usage: `shotix <URL|FILE>... [--sizes LIST | --widths LIST [--height N]] [--dpr N] [--theme LIST] [--out DIR] [--mobile] [--hide SEL]... [--cookie NAME=VALUE]... [--storage-theme-key KEY] [--wait MS] [--timeout MS] [--collection FILE|NAME] [--preset FILE|NAME] [--chrome PATH] [--json]`.
  - `--version` and `--help` come from clap.
  - `Args::into_job(self, lib: Option<&Library>) -> Result<Job, CliError>`, merge order:
    1. `Settings::default()`;
    2. preset (file or library name), or the collection's effective settings;
    3. explicit flags (only those given; use `Option`s in `Args`).
  - Collection URLs are prepended to positional inputs.
  - The library is read only when a NAME is given or for the browser choice; it is never written.
  - Output:
    - with `--json`, every `Event` as one JSON line on stdout;
    - otherwise `✓ <file>` on stdout, and `  ! <message> for <url>` and `✗ <url> @ <width> <theme>: <message>` on stderr, the texts of `shoot.mjs`;
    - browser download progress goes to stderr (`Downloading browser … 64/151 MB`).
  - Exit codes: 0 all ok; 1 any shot failed or fatal; 2 usage error (clap's default).
  - No URLs → print help, exit 1 (as `shoot.mjs`).

- [ ] **Step 1: Write the failing tests** (`assert_cmd`, `SHOTIX_HOME` set to a tempdir, `SHOTIX_CHROME` from `support` or a downloaded browser, the fixture server reused via a small copy of `support` or `#[path]`):
  - `no_urls_prints_help_exit_1`;
  - `unknown_flag_exit_2`;
  - `flags_override_preset_file` (`into_job` unit test: preset dpr 2 + `--dpr 3` → 3);
  - `collection_by_name_from_library`;
  - `preset_file_example` (loads `examples/example.shotix.json` → cookies and storage key set);
  - `json_mode_emits_ndjson` (each stdout line parses; first `start`, last `end`);
  - `exit_code_1_on_failed_shot` (`/missing` is a warn, not a failure → exit 0; `/slow` with `--timeout 500` → exit 1);
  - `widths_use_height`.
- [ ] **Step 2–4:** Run (`cargo test -p shotix-cli`), implement, run. Expected: PASS.
- [ ] **Step 5:** Stage; commit if approved: `feat(cli): shotix command line`.

### Task 9: Parity check against the old tool and coverage

**Files:**
- Create: `docs/plans/2026-12-08-parity-report.md`

- [ ] **Step 1:** Measure coverage: `cargo install cargo-llvm-cov` (if missing), then `cargo llvm-cov -p shotix-core --lib --summary-only`. Expected: line coverage ≥ 90 % for `settings`, `urls`, `library`, `exchange`, `update`, `browser` (not `engine`). Add unit tests where it is lower.
- [ ] **Step 2:** If a local test site of a CMS-based website is running (for example `https://shop.example.test/`), run both tools on its home page and one subpage:
  - old: `node ~/_dev/screenshot-app/shoot.mjs <url> --theme light,dark --mobile --out /tmp/old`, run from a scratch copy if the user does not allow running it in place;
  - new: `cargo run -p shotix-cli -- <url> --theme light,dark --mobile --preset examples/example.shotix.json --out /tmp/new`.

  If no such site is running, ask the user for a URL.
- [ ] **Step 3:** Compare the pairs: image dimensions equal (±1 px height), and a visual side-by-side check of reveal blocks, banners, sliders and the header state. Record the findings and any differences with their cause in the parity report. Fix any regression in the engine before moving on.
- [ ] **Step 4:** Stage; commit if approved: `test: parity report against screenshot-app`.
