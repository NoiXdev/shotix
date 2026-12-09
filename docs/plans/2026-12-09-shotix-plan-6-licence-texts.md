# Shotix Plan 6 — Full licence texts in every package Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every Shotix download (DMG, Windows installer, Linux packages, CLI archives) carries the full licence texts and copyright notices of all third-party components it ships.

**Architecture:** `scripts/notices.mjs` gains a second output, `THIRD-PARTY-LICENSES.txt`, generated from the same component list as `THIRD-PARTY-NOTICES.md`: the licence files each crate and npm package ships, grouped by identical text. The app bundles it (and `LICENSE`) as resources; the CLI archives include it; CI checks it is current.

**Tech Stack:** Node 24 script, `cargo metadata`, `license-checker-rseidelsohn` (already used), Tauri `bundle.resources`.

**Spec:** Release checklist section 1 item 2 (`docs/plans/2026-12-08-release-checklist.md`), decided by the user on 2026-12-09: "Volltexte vorher einbauen".

## Global Constraints

- Same component set as `THIRD-PARTY-NOTICES.md`: crates reachable from `shotix-app`/`shotix-cli` via non-dev edges, all target platforms; production npm packages. Workspace crates excluded.
- Text source per component, in order: files in the package root matching `/^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT)([-._].*)?$/i` (all matches, sorted by name; for crates the directory of `manifest_path`; `license_file` from metadata if set); if none, the SPDX standard text for each licence id in its expression, from vendored files `scripts/licenses/<SPDX-ID>.txt` (one per id in deny.toml's allow-list plus `CDLA-Permissive-2.0`; texts from spdx.org/licenses, unmodified), with a line `No licence file shipped with the package; standard text of <ID>.`
- Output `THIRD-PARTY-LICENSES.txt`: plain UTF-8, LF, deterministic (sorted, no timestamps). Identical texts (after trimming trailing whitespace per line) appear once, headed by the sorted list `name version` of the packages using it. A header says what the file is and points to `THIRD-PARTY-NOTICES.md`.
- `npm run notices` writes both files; `npm run notices:check` fails when either is stale. A component whose expression has an id without a vendored text and no shipped file fails generation with its name.
- Ship: `src-tauri/tauri.conf.json` `bundle.resources` maps `../LICENSE` → `LICENSE.txt` and `../THIRD-PARTY-LICENSES.txt` → `THIRD-PARTY-LICENSES.txt`; release CLI archives (`.github/workflows/release.yml`) add `THIRD-PARTY-LICENSES.txt` next to `THIRD-PARTY-NOTICES.md`; `README.md` licence section mentions both files.
- No new npm or cargo dependency. Commits conventional with footer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; never push.

## Review Focus

1. A crate with only `LICENSE-MIT` and `LICENSE-APACHE` (dual): both texts included.
2. Windows/Linux-only crates (e.g. `windows-sys`, `gtk`): present even though the generator runs on macOS (`cargo metadata` covers all targets; `cargo fetch` may be needed in CI before generation — the check job must run it).
3. Determinism: running `npm run notices` twice gives byte-identical output on macOS and in CI (ubuntu).
4. A package whose licence file is named `LICENSE.md` or `license` (lower case): found.
5. The release bundle really contains the file: `npm run tauri build -- --debug --bundles app` → `Shotix.app/Contents/Resources/THIRD-PARTY-LICENSES.txt` exists.

---

### Task 1: Generator, vendored SPDX texts, check

**Files:** Modify `scripts/notices.mjs` (or split licence-text collection into `scripts/licence-texts.mjs` if it grows past ~120 lines); Create `scripts/licenses/*.txt`; Create `THIRD-PARTY-LICENSES.txt` (generated); Test `scripts/licence-texts.test.mjs` (vitest picks up `scripts/**/*.test.mjs` if configured — check `vitest.config`/existing `scripts/check-versions.test.mjs` pattern).

- [ ] Step 1: Failing tests (pure functions, temp dirs): finds `LICENSE-MIT` + `LICENSE-APACHE`; finds lower-case `license`; falls back to SPDX text with the note line; unknown id without file throws naming the package; grouping merges identical texts and sorts package lists; output deterministic.
- [ ] Step 2: Run, see them fail.
- [ ] Step 3: Implement; vendor SPDX texts; generate the file.
- [ ] Step 4: `npm run notices:check` passes; run generation twice → identical; CI job `licences` runs `cargo fetch --locked` before `notices:check` if not already.
- [ ] Step 5: Gates (`npm test`, lint, format:check, notices:check). Commit `build: full third-party licence texts`.

### Task 2: Ship the file

**Files:** `src-tauri/tauri.conf.json`, `.github/workflows/release.yml`, `README.md`.

- [ ] Step 1: Add `bundle.resources` mapping; add the file to the CLI archive staging and its `files` list.
- [ ] Step 2: `npm run tauri build -- --debug --bundles app` and check `Shotix.app/Contents/Resources/` holds `LICENSE.txt` and `THIRD-PARTY-LICENSES.txt`.
- [ ] Step 3: README licence section names both files. Gates. Commit `build: ship licence texts with the app and the command line archives`.
