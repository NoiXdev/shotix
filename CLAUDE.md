# Shotix

Full-page website screenshots at several sizes, light and dark. A Tauri 2 app
(Vue 3 GUI) and a `shotix` CLI over one Rust capture engine (`shotix-core`).

## Commands

- `npm ci`, `npm run tauri dev`: set up and run the app.
- `npm test`, `npx vue-tsc --noEmit`, `npm run lint`, `npm run format:check`
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace` (capture tests: `-- --test-threads=1`)
- `cargo run -q -p shotix-cli -- --help`
- `npm run versions:check`, `npm run licenses:npm`, `npm run notices:check`

Toolchain: Rust 1.99 (`rust-toolchain.toml`), Node 24.

## Invariants

- **Parity with `shoot.mjs`**: the capture steps match the original tool
  (`shoot.mjs`, reference only, never edited); see the parity report,
  `docs/plans/2026-12-08-parity-report.md`.
- **No customer-specific code.** Site-specific cookies, selectors and storage
  keys are settings and example files, never defaults.
- **Public-text rule**: `README.md`, issue templates and website copy name no
  tech stack. Say "browser engine". `CONTRIBUTING.md`, specs and plans may.
  Fixed identifiers are accepted where they appear (`SHOTIX_CHROME`,
  `--chrome`); the prose around them stays neutral.
- **i18n key parity**: `en`, `de`, `fr` and `pl` carry identical keys.
- **One version everywhere**: each crate states its own `version` (the shared
  release workflow bumps only `[package]` versions), equal to `package.json`.
- Code, comments, commits and docs in English; conventional commits.
- Local only until asked: no pushes, no repository creation.
