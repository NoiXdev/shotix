# Shotix Plan 5 — Job subfolder and always-on-top Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A per-run job subfolder setting (app default on, CLI default off) and an always-on-top app setting.

**Architecture:** The engine in `shotix-core` creates the job folder from `Settings.subfolder` and a job name passed in `Job`, so app and CLI share naming. The CLI adds `--subfolder`/`--no-subfolder`. The app passes the loaded collection's name and exposes both settings in the settings panel; always-on-top is a Rust command the front end calls.

**Tech Stack:** Rust (shotix-core, shotix-cli, src-tauri), Vue 3 + brix 1.0 + vue-i18n, vitest, chrono (local time).

**Spec:** `docs/specs/2026-12-09-job-subfolder-always-on-top-design.md` (addendum to `docs/specs/2026-12-08-shotix-design.md`)

## Global Constraints

- Subfolder name: `<collection name> YYYY-MM-DD HH-MM-SS` (local time), or `YYYY-MM-DD HH-MM-SS` without a usable name. chrono format string `%Y-%m-%d %H-%M-%S`.
- Safe name: control chars and `/ \ : * ? " < > |` → `-`; trim whitespace; drop leading dots and trailing dots/spaces; at most 80 characters (chars, not bytes); empty → no name.
- Collision: append ` (2)`, ` (3)`, … until the folder does not exist.
- `Settings::default().subfolder == false`; `Settings::gui_default(..).subfolder == true`; settings JSON without `subfolder` loads as `false`.
- `Library.always_on_top` (`alwaysOnTop` in JSON): default `false`; a library file without it loads as `false`.
- A run aborted before it starts creates no job folder; its summary reports the base folder.
- New crate: `chrono` with `default-features = false, features = ["clock", "std"]` only. `cargo deny check licenses` stays green; `npm run notices` regenerated and committed if `THIRD-PARTY-NOTICES.md` changes.
- UI strings in de, en, pl, fr; no tech-stack words in UI strings or user docs.
- Gates before each commit: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --lib`, `npm test`, `npx vue-tsc --noEmit`, `npm run lint`, `npm run format:check`, `npm run notices:check`.
- Conventional commits, footer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never push.

## Review Focus

1. **Collection name with `/` or `..`** (e.g. `Kunde/Shop`, `..`): never escapes the output folder; becomes `Kunde-Shop …` or the time-only name (Task 1 tests).
2. **Two runs in the same second**: the second gets ` (2)`, nothing overwritten (Task 1 test).
3. **Old library / exchange file without the new fields** loads, subfolder off, always-on-top off (Task 1 tests).
4. **Run cancelled during browser download** in the app: no empty job folder created (Task 3 test on `unstarted_summary` path).
5. **CLI preset saved in the app with subfolder on** used via `--preset`: subfolder applies; `--no-subfolder` turns it off (Task 2 tests).

---

### Task 1: Core — setting, job name, job folder, library field

**Files:**
- Create: `crates/shotix-core/src/jobdir.rs` (+ `pub mod jobdir;` in `lib.rs`)
- Modify: `crates/shotix-core/Cargo.toml`, `Cargo.toml` (workspace dep if deps are declared there), `crates/shotix-core/src/settings.rs`, `crates/shotix-core/src/engine/mod.rs`, `crates/shotix-core/src/library.rs`
- Modify (compile only, `name: None`): every `Job { urls, settings }` constructor in `crates/shotix-cli` and `src-tauri`
- Test: unit tests in the same files

**Interfaces:**
- Produces:
  - `Settings.subfolder: bool` (serde `subfolder`)
  - `Job.name: Option<String>` — the job's name for its folder
  - `Library.always_on_top: bool` (serde `alwaysOnTop`)
  - `jobdir::safe_name(name: &str) -> Option<String>`
  - `jobdir::dir_name(name: Option<&str>, at: chrono::NaiveDateTime) -> String`
  - `jobdir::create_unique(base: &Path, dir_name: &str) -> std::io::Result<PathBuf>` (async, tokio fs; creates `base` too)

- [ ] **Step 1: Write failing tests** in `jobdir.rs`:
  - `safe_name("Kunde/Shop") == Some("Kunde-Shop")`, `safe_name("  a:b  ") == Some("a-b")`, `safe_name("..") == None`, `safe_name("  ") == None`, `safe_name("x. ") == Some("x")`, `safe_name(&"é".repeat(100))` has 80 chars.
  - `dir_name(Some("Shop"), 2026-12-09 14:32:05) == "Shop 2026-12-09 14-32-05"`; `dir_name(None, …) == "2026-12-09 14-32-05"`; `dir_name(Some("/"), …) == "2026-12-09 14-32-05"`.
  - `create_unique` in a tempdir: first call → `base/X`, second → `base/X (2)`, third → `base/X (3)`; all exist as dirs.
  - settings: JSON `{}` → `subfolder == false`; `Settings::gui_default(p).subfolder == true`.
  - library: a library JSON without `alwaysOnTop` loads with `always_on_top == false`; round-trip keeps `true`.
- [ ] **Step 2:** Run `cargo test -p shotix-core --lib` — the new tests fail to compile/fail.
- [ ] **Step 3: Implement.** Add chrono. In `shoot_recorded`, after `create_out_dir`, when `settings.subfolder` call `create_unique(&out, &dir_name(job.name.as_deref(), Local::now().naive_local()))` and use its absolute path as `out` for `Event::Start`, `Summary` and every shot. Follow `Library`'s existing pattern for defaults of top-level fields (see the comment at `library.rs:22`).
- [ ] **Step 4:** Engine test (existing engine test style, no browser if the module has a no-URL / zero-total path): a job with `subfolder: true`, `name: Some("Shop")` and zero URLs reports `Summary.out` under the base folder whose file name starts with `Shop 20`. If the engine returns before creating folders for zero URLs, test with the existing capture-test harness instead and mark it `#[ignore]`-free only if the harness already runs in `--lib`.
- [ ] **Step 5:** Fix all `Job { .. }` constructors (`name: None`), run all gates, commit `feat(core): job subfolder setting and always-on-top library field`.

### Task 2: CLI — flags and job name

**Files:**
- Modify: `crates/shotix-cli/src/args.rs`, `crates/shotix-cli/src/main.rs` if the job is built there
- Test: `args.rs` tests

**Interfaces:**
- Consumes: Task 1 `Settings.subfolder`, `Job.name`
- Produces: `--subfolder` (help: "Write each run to a subfolder named after the collection and the time.") and `--no-subfolder` (help: "No subfolder, even if the preset or collection turns it on."), `conflicts_with` each other, as `--mobile`/`--no-mobile`.

- [ ] **Step 1: Failing tests:** `--subfolder` sets it; default job has it off; a preset/collection with `subfolder: true` keeps it on; `--no-subfolder` turns it off; both flags together are a usage error; `--collection <library name or exchange file>` sets `Job.name` to the collection's name; no `--collection` → `Job.name == None`.
- [ ] **Step 2:** Run, see them fail.
- [ ] **Step 3:** Implement next to the `mobile` handling in `Args::into_job` (or its equivalent).
- [ ] **Step 4:** Gates; check `shotix --help` lists both flags. Commit `feat(cli): --subfolder and --no-subfolder`.

### Task 3: App — run name, always-on-top, settings UI

**Files:**
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` (register command), `src/lib/types.ts`, `src/lib/api.ts`, `src/lib/run.ts`, `src/App.vue`, `src/components/AdvancedSettings.vue`, `src/locales/{de,en,pl,fr}.ts`, plus any TS test fixtures that build a full `Settings`/`Library`
- Test: Rust unit tests in `commands.rs`; vitest `AdvancedSettings.test.ts`, `App.test.ts`, `run` tests

**Interfaces:**
- Consumes: Task 1
- Produces:
  - `run_shoot(urls, settings, name: Option<String>)`; TS `api.runShoot(urls, settings, name: string | null)`
  - `#[tauri::command] set_always_on_top(app, on: bool) -> Result<(), String>` on window `main`; TS `api.setAlwaysOnTop(on: boolean)`
  - TS `Settings.subfolder: boolean`, `Library.alwaysOnTop: boolean`

- [ ] **Step 1: Failing tests:**
  - Rust: `unstarted_summary` creates no folder and reports the base folder with `subfolder: true`.
  - vitest: AdvancedSettings shows a switch `data-testid="subfolder"` bound to `settings.subfolder`, under the output folder, with a hint showing an example name; a switch `data-testid="always-on-top"` bound to `library.alwaysOnTop` next to the update check.
  - vitest: starting a run with a loaded collection passes its name; without one passes `null`.
  - vitest: App calls `api.setAlwaysOnTop` with the library value after load and again when it changes.
- [ ] **Step 2:** Run, see them fail.
- [ ] **Step 3: Implement.** Name = the collection whose id is `library.working.collectionId`, else `null`. Strings (de/en/pl/fr), e.g. en: `subfolder: 'Subfolder for each run'`, `subfolderHint: 'For example “{example}”'`, `alwaysOnTop: 'Keep window on top'`; translate naturally for de/pl/fr. Locale key parity tests must pass.
- [ ] **Step 4:** Gates (incl. clippy on `src-tauri`). Commit `feat(app): job subfolder and always-on-top settings`.

### Task 4: User docs

**Files (worktree `~/_dev/noix-docs-shotix`, branch `docs/shotix`):**
- Modify: `src/content/docs/shotix/reference/settings.md` (both settings), `src/content/docs/shotix/guide/command-line.md` (flags table, `--collection` note on the job name), `src/content/docs/shotix/guide/options.mdx` (output folder section: subfolder per run), `src/content/docs/shotix/guide/collections-and-presets.mdx` if it lists what a preset stores.
- Also in the shotix repo: `README.md` only if it lists CLI flags or settings.

- [ ] **Step 1:** Write the text: defaults (app on, command line off), the name pattern with an example, the collision suffix, always-on-top. No tech-stack words: `grep -riE "tauri|rust|chromium|cdp|vue|brix|playwright"` on changed files returns nothing new.
- [ ] **Step 2:** `npm run build` in the worktree succeeds.
- [ ] **Step 3:** Commit in the worktree `docs(shotix): job subfolder and always-on-top`.
