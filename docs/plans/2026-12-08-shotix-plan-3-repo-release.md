# Shotix Plan 3 — Repository, CI, release and brand Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make `~/_dev/shotix` a complete public NoiX repository:
- licence, community files and templates;
- a licence-compliance gate and full CI;
- a release workflow on the shared NoiX Tauri workflow, with a Homebrew cask;
- the wordmark, lockups and banner.

All of this is verified locally, nothing is pushed.

**Architecture:**
- CI and release are GitHub Actions in `.github/workflows/`.
- `release.yml` calls `NoiXdev/github-workflows/.github/workflows/create_tauri_changelog_version_release.yaml@main`, then adds a CLI-archive job and the Homebrew bump.
- The cask is prepared on a local branch of `~/_dev/homebrew-tap`.

**Tech Stack:** GitHub Actions, cargo-deny, cargo-llvm-cov, license-checker-rseidelsohn (npm), commitlint, actionlint, rsvg-convert.

**Spec:** `docs/specs/2026-12-08-shotix-design.md`

**Depends on:** Plans 1 and 2 complete.

## Global Constraints

- All of Plan 1's Global Constraints apply.
- **Public texts** (`README.md`, issue template copy, cask `desc`) name no tech stack: no Tauri, Rust, Chromium, Chrome for Testing, CDP, Vue, brix. Say "a browser engine is downloaded once on first launch". `CONTRIBUTING.md` may name everything.
- Contacts: security `security@noix.dev`, project page `https://www.noix.dev/projekte/shotix`, docs `https://docs.noix.dev/shotix/`.
- Licence: MIT, `Copyright (c) 2026 NoiXdev`.
- The licence allow-list is exactly the Plan 1 list; deny GPL, LGPL, AGPL, SSPL and unlicensed.
- Release inputs: `platforms: macos,windows,linux`, `product_name: Shotix`, `rust_workspace: .`, `cargo_lock: Cargo.lock`, `tauri_dir: src-tauri`, `extra_crates: crates/shotix-core,crates/shotix-cli`, `secrets: inherit`.
- Third-party actions are pinned by commit SHA with a version comment, as in the shared workflow.

## Review Focus

1. **A new transitive dependency under a non-allowed licence** arrives through Dependabot: CI must fail with the crate or package name, not pass silently. Test: `deny_rejects_gpl_fixture` (Task 2).
2. **`THIRD-PARTY-NOTICES.md` out of date** after a dependency bump: CI fails and says which command regenerates it. Test: `notices --check` against a stale file (Task 2).
3. **A prerelease** (`1.1.0-beta.1`): the Homebrew bump must not run, while the GitHub release is still created. Test: `actionlint` plus a reviewed `if:` on `is-prerelease == 'false'` (Task 4).
4. **A release run without Apple secrets** (a fork, or before the repo is public): the macOS build comes out unsigned, and the workflow must not fail on the cask step. Test: a dry-run review of the step conditions (Task 4).
5. **The CLI archive for Windows**: it must contain `shotix.exe` and the licence file, not the GUI binary. Test: the packaging step lists the archive contents and fails if `shotix-app` is inside (Task 4).

---

### Task 1: Community files and templates

**Files:**
- Create: `LICENSE`, `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, `CLAUDE.md`, `.editorconfig`, `.github/ISSUE_TEMPLATE/{bug_report.yml,feature_request.yml,config.yml}`, `.github/pull_request_template.md`, `.github/dependabot.yml`, `commitlint.config.mjs`

- [ ] **Step 1:** Model the files on `~/_dev/mac-commander/.github/ISSUE_TEMPLATE/*`, `~/_dev/mac-commander/SECURITY.md` and `~/_dev/radarix` (= `~/_dev/git-overview`) `CONTRIBUTING.md`, with Shotix specifics:
  - `bug_report.yml` fields:
    - Shotix version, OS and version, "App or command line" (dropdown);
    - the URL (with a note: leave out private or staging URLs if they are confidential and describe the page instead);
    - settings used (or attach the exported `.shotix.json`, without cookies that hold secrets);
    - what happened / what was expected, screenshots.
  - `feature_request.yml`: problem, idea, alternatives.
  - `config.yml`: blank issues on, plus security and project-page links (format as mac-commander).
  - `README.md` (public): logo banner (`brand/logo/shotix-banner.svg`, Task 3), one-paragraph pitch, features, install (Homebrew `brew install --cask noixdev/tap/shotix`, DMG, Windows installer with a SmartScreen note, Linux .deb/.rpm/AppImage), first steps, command-line quick start, links to docs and website, licence.
  - `CONTRIBUTING.md`: stack, layout, prerequisites (Rust 1.99, Node 24), `npm ci`, `npm run tauri dev`, the gates (the list from Task 2), conventional commits, the release process (Actions → Release → bump).
  - `CLAUDE.md`: a short project guide (commands, invariants: parity with `shoot.mjs`, no customer-specific values in code, public-text rule, i18n key parity).
  - `CHANGELOG.md`: a header only; the release workflow fills it.
  - `dependabot.yml`: `cargo` (/), `npm` (/), `github-actions` (/); weekly; grouped minor+patch.
  - `commitlint.config.mjs`: copy from `~/_dev/noix-brix/commitlint.config.mjs`.
- [ ] **Step 2:** Run `actionlint` (it skips non-workflow files) and `npx --yes @action-validator/cli .github/dependabot.yml` if available, otherwise `python3 -c "import yaml,sys;[yaml.safe_load(open(f)) for f in sys.argv[1:]]" .github/ISSUE_TEMPLATE/*.yml .github/dependabot.yml`. Expected: no errors.
- [ ] **Step 3:** Run `grep -inE "tauri|rust|chrom|cdp|vue|brix" README.md .github/ISSUE_TEMPLATE/*.yml`. Expected: no matches (the public-text rule).
- [ ] **Step 4:** Stage; commit if approved: `docs: licence, community files and issue templates`.

### Task 2: Licence gate and third-party notices

**Files:**
- Create: `deny.toml`, `scripts/notices.mjs`, `THIRD-PARTY-NOTICES.md`, `scripts/npm-licenses.mjs`
- Modify: `package.json` (scripts `notices`, `notices:check`, `licenses:npm`)

**Interfaces:**
- Produces:
  - `npm run notices` writes `THIRD-PARTY-NOTICES.md`: Rust crates from `cargo metadata` and npm production deps from `license-checker-rseidelsohn --production --json`, as a table of name, version, licence, repository, sorted by name.
  - `npm run notices:check` regenerates in memory and exits 1 with `THIRD-PARTY-NOTICES.md is stale — run npm run notices` on a diff.
  - `npm run licenses:npm` fails on any production npm dependency outside the allow-list.
  - `deny.toml`:
    - `[licenses] allow` = the allow-list, `confidence-threshold = 0.9`;
    - `[advisories]` default (deny vulnerabilities, warn unmaintained);
    - `[bans] multiple-versions = "warn"`;
    - `[sources] unknown-registry = "deny"`, `unknown-git = "deny"`.
  - An exception needs `[[licenses.exceptions]]` with a `# why:` comment.
- [ ] **Step 1:** Run `cargo install cargo-deny --locked`, then `cargo deny check licenses advisories bans sources`. Expected after writing `deny.toml`: PASS. If a crate fails, inspect it; add an exception only for a licence that is within the policy's spirit, and with a `# why:` comment.
- [ ] **Step 2:** `deny_rejects_gpl_fixture`: in a scratch copy, add a dependency on a GPL crate (for example `readline-sys` or any crate whose `license = "GPL-3.0"`), then run `cargo deny check licenses`. Expected: FAIL naming the crate. Delete the scratch copy.
- [ ] **Step 3:** Run `npm run notices && npm run notices:check`. Expected: exit 0. Edit one line of the file, then `npm run notices:check`. Expected: exit 1 with the stale message. Regenerate.
- [ ] **Step 4:** Run `npm run licenses:npm`. Expected: exit 0.
- [ ] **Step 5:** Stage; commit if approved: `build: licence gate and generated third-party notices`.

### Task 3: Wordmark, lockups and banner

**Files:**
- Create: `brand/logo/shotix-wordmark.svg`, `shotix-wordmark-light.svg`, `shotix-lockup.svg`, `shotix-lockup-light.svg`, `shotix-banner.svg` (1000×320), `shotix-avatar.svg`, the PNG renders in `brand/logo/png/`, `brand/tokens.json`
- Modify: `brand/README.md`

- [ ] **Step 1:** Follow the Hortix brand (`~/_dev/docker-backup-manager/brand/`):
  - the wordmark "shotix" in JetBrains Mono ExtraBold, tracking −0.045em, outlined to paths (use the Hortix `brand/tools` approach, an opentype.js script, in a scratch dir);
  - the final `x` in Shotix red (the Plan 2 Task 1 hex) on dark, and a deeper red on light, with contrast ≥ 3:1 for large text, measured and noted in the README;
  - foreground `#F2F4F8` on ink `#0E1117`, `#0E1117` on light.
  - `tokens.json`: the colours with their roles.
- [ ] **Step 2:** Render the PNGs with `rsvg-convert` and view each one. The wordmark must have no font dependency (`grep -c "<text" brand/logo/*.svg` → 0).
- [ ] **Step 3:** Stage; commit if approved: `feat(brand): wordmark, lockups and banner`.

### Task 4: CI and release workflows

**Files:**
- Create: `.github/workflows/ci.yml`, `.github/workflows/release.yml`

**Interfaces:**
- `ci.yml` (on push to main and pull_request; concurrency per ref; `permissions: contents: read`):
  - `frontend` (ubuntu): `npm ci`, `npm run lint`, `npm run format:check`, `npx vue-tsc --noEmit`, `npm test`.
  - `rust` (ubuntu, with the Tauri Linux deps as in nfc-keyboard-emulator `ci.yml`):
    - `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`;
    - `cargo test --workspace --lib --bins`;
    - `cargo llvm-cov -p shotix-core --lib --fail-under-lines 90 --ignore-filename-regex 'engine/'`.
  - `capture` (ubuntu): cache `target/test-browser` keyed by `CHROME_VERSION` (grep it from `browser.rs`); `cargo test -p shotix-core --test capture -- --test-threads=1`; `cargo test -p shotix-cli`.
  - `licences` (ubuntu): `cargo deny check licenses advisories bans sources` (`EmbarkStudios/cargo-deny-action`, SHA-pinned), `npm run licenses:npm`, `npm run notices:check`.
  - `commits` (pull_request only): commitlint over `base..head`.
  - `build` (matrix macos-latest, windows-latest; needs frontend+rust): `npm ci`, `npx tauri build --debug --no-bundle`, then a smoke test that `src-tauri/binaries/shotix-*` runs `--version`.
- `release.yml`:
  - `on: workflow_dispatch` with inputs `bump` (choice patch/minor/major), `prerelease_id` (string, default ""), `dry_run` (boolean).
  - Jobs:
    1. `release`: `uses:` the shared workflow with the Global Constraints inputs plus `bump`, `prerelease_id`, `dry_run`; `secrets: inherit`.
    2. `cli-archives` (needs `release`; matrix ubuntu-latest → `x86_64-unknown-linux-gnu` tar.gz, windows-latest → `x86_64-pc-windows-msvc` zip):
       - checkout the tag `needs.release.outputs.tag`;
       - `cargo build -p shotix-cli --release --target …`;
       - package `shotix[.exe]` + `LICENSE` + `THIRD-PARTY-NOTICES.md` as `shotix-cli-<version>-<target>.(tar.gz|zip)`;
       - list the contents and fail if `shotix-app` is present;
       - `gh release upload`; skipped on `dry_run`.
    3. `homebrew` (needs `release`; `if: ${{ !inputs.dry_run && needs.release.outputs.is-prerelease == 'false' && needs.release.outputs.dmg-sha256 != '' }}`): the Radarix pattern from `~/_dev/git-overview/.github/workflows/release.yml` lines 230–296:
       - check whether `Casks/shotix.rb` exists in the tap;
       - `gh workflow run bump.yml --repo NoiXdev/homebrew-tap -f kind=cask -f name=shotix -f version=<v> -f sha256=<sha>` with `TAP_TOKEN`;
       - on 403, print the manual command.
  - The announcement comes from the shared workflow; do not add a second one.
- [ ] **Step 1:** Write both workflows.
- [ ] **Step 2:** Run `actionlint .github/workflows/*.yml`. Expected: no findings.
- [ ] **Step 3:** Run every CI command locally in order, the same commands as the jobs on the host OS (`npm run lint`, …, `cargo llvm-cov … --fail-under-lines 90 …`, the capture tests, `cargo deny …`, `npx tauri build --debug --no-bundle`). Expected: all green. Record the run in the task report.
- [ ] **Step 4:** Read the shared workflow inputs once more (`gh api repos/NoiXdev/github-workflows/contents/.github/workflows/create_tauri_changelog_version_release.yaml --jq .content | base64 -d`) and confirm every input name used exists and that the outputs `tag`, `is-prerelease` and `dmg-sha256` are spelled as declared there.
- [ ] **Step 5:** Stage; commit if approved: `ci: checks, licence gate and release on the shared tauri workflow`.

### Task 5: Homebrew cask (local branch in homebrew-tap)

**Files:**
- Create in `~/_dev/homebrew-tap` on a new local branch `feat/shotix-cask`: `Casks/shotix.rb`

- [ ] **Step 1:** Run `git -C ~/_dev/homebrew-tap status --short`. If it is dirty, stop and ask the user. Otherwise run `git -C ~/_dev/homebrew-tap switch -c feat/shotix-cask`.
- [ ] **Step 2:** Write the cask on the model of `Casks/radarix.rb`:
  - `version "0.1.0"`, a placeholder `sha256 :no_check`, with a comment that the first real release replaces both;
  - `url "https://github.com/NoiXdev/shotix/releases/download/v#{version}/Shotix_#{version}_universal.dmg"`: confirm the DMG name tauri-action produces for a universal build and adjust;
  - `name "Shotix"`, `desc "Full-page website screenshots at several sizes, light and dark"`, `homepage "https://www.noix.dev/projekte/shotix"`;
  - `depends_on macos: ">= :ventura"`: match `minimumSystemVersion` in `tauri.conf.json`, and set that to `13.0` if unset;
  - `app "Shotix.app"`;
  - `binary "#{appdir}/Shotix.app/Contents/MacOS/shotix"`;
  - `zap trash: ["~/Library/Application Support/dev.noix.shotix", "~/Library/Caches/dev.noix.shotix", "~/Library/WebKit/dev.noix.shotix", "~/Library/Saved Application State/dev.noix.shotix.savedState"]`. Note in a comment that `config_dir` and `data_dir` are both `Application Support` on macOS, so the library and the downloaded browser go together.
- [ ] **Step 3:** Run `brew style --fix Casks/shotix.rb` (when brew is available), then `ruby -c Casks/shotix.rb`. Expected: no offences or syntax errors. `brew audit` needs the real release and is not run now.
- [ ] **Step 4:** Leave the branch unpushed and do not commit unless approved: `feat: add shotix cask`.

### Task 6: Release hardening (carries from Plans 1 and 2)

Added at execution time from the carries in the Plan 1 and Plan 2 reviews. Each code item gets a failing test first.

**Files:**
- Modify: `src-tauri/src/menu.rs`, `src-tauri/Info.plist` (create if absent, merged by the bundler), `src/locales/*.json`, `crates/shotix-cli/src/args.rs`, `src-tauri/src/commands.rs`, `crates/shotix-core/src/{naming or the module that builds file names,browser.rs,engine/*}`, `src/lib/library.ts`
- Create: `docs/plans/2026-12-08-release-checklist.md`

- [ ] **Step 1: Menu localisation.**
  - Every menu label (app menu About/Services/Hide/Hide Others/Show All/Quit, File, Edit, Window) comes from the catalogues in all four languages; the menu is rebuilt when the UI language changes.
  - `CFBundleLocalizations` = `de`, `en`, `pl`, `fr` in the bundle's Info.plist, so the native open/save panels follow the system language.
  - Test: the menu builder yields the catalogue labels for each language (unit test on the label table; no window needed).
- [ ] **Step 2: CLI `--collection` reads URLs only.** Library collection entries go through the URL parser, never through the file-list reader; a non-URL entry is an error naming the entry. Test: a collection holding a local file path fails and does not read the file.
- [ ] **Step 3: `open_folder` refuses macOS bundles** (a directory whose name ends in `.app`, `.bundle`, `.framework`, case-insensitive) with a clear error. Test.
- [ ] **Step 4: IPv6 hosts in file names.** `[`, `]` and `:` in a host become `-` in output file names. Test with `http://[::1]:8080/`. Existing parity names are unchanged.
- [ ] **Step 5: Pinned browser archives.** Download the Chrome for Testing headless-shell archives for 158.0.8127.107 (mac-arm64, mac-x64, linux64, win64) once, compute SHA-256, store them in `browser.rs` per platform; the installer verifies the archive before unpacking and fails with a clear error on mismatch (no unpacked files left). Tests: mismatch → error and clean target dir; the pinned table covers every supported platform.
- [ ] **Step 6: Profile directory removal** waits until the browser process has exited (bounded, at most 2 s), then removes the directory, retrying briefly on failure. Test with the real browser where available.
- [ ] **Step 7: Output-folder check agrees with the backend on every platform.** The UI's full-path check follows the platform the app runs on (Windows: drive or UNC; macOS/Linux: `/` or `~/`). Tests for both rule sets.
- [ ] **Step 8: CI-robust tests.** `unwritable_out_dir` skips with a message when running as root; the capture test's `elapsed < 10s` bound becomes a generous bound or is removed if it asserts nothing the spec needs.
- [ ] **Step 9: Release checklist** `docs/plans/2026-12-08-release-checklist.md` lists what only a person or the first CI run can verify, each with how to check it:
  - app acceptance M1–M5 (`docs/plans/2026-12-08-app-acceptance.md`);
  - parity on a second site;
  - Windows: browser version read (`probe_version`), the exit kill via `taskkill`, `.ico` margin, SmartScreen note;
  - Linux: icon margin, AppImage launch;
  - the universal macOS sidecar (`lipo`) in the release build;
  - Apple signing and notarisation secrets present; first `brew audit --cask shotix` after the first release.
- [ ] **Step 10:** all gates green; commit per logical change.
