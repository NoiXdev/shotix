# Contributing to Shotix

Thanks for wanting to help. Bug reports, ideas and pull requests are welcome.

## Before you start

- **Bugs and ideas:** open an issue with one of the templates.
- **Larger changes:** open an issue first and describe what you have in mind,
  so we can agree on the direction before you spend time on code.
- **Security problems:** do not open a public issue. See [SECURITY.md](SECURITY.md).

## Stack

A Cargo workspace with a Tauri 2 desktop app (Vue 3, `@noix-dev/brix-vue`,
vue-i18n) and a shared Rust capture engine that drives a headless browser over
the Chrome DevTools Protocol.

## Layout

| Path | What it holds |
|---|---|
| `crates/shotix-core` | Capture engine, settings and library model, browser download, update check. No Tauri or CLI dependencies. |
| `crates/shotix-cli` | The `shotix` command line tool (clap) on top of the core. |
| `src-tauri` | The desktop app shell: window, commands, events. |
| `src` | The GUI (Vue), with locales in `src/locales`. |
| `brand` | Logo, wordmark and app icon sources. |
| `examples` | Example exchange files. |
| `docs/specs`, `docs/plans` | Design specs and implementation plans. |

## Prerequisites

- Rust 1.99 (pinned in `rust-toolchain.toml`, so `rustup` picks it up)
- Node 24
- The platform libraries Tauri needs (see the Tauri prerequisites for your OS)

## Set up

```sh
npm ci
npm run tauri dev
```

The first run downloads the browser engine into the app data folder. Set
`SHOTIX_CHROME` to an installed Chrome-compatible browser to skip that, and
`SHOTIX_HOME` to keep a development library and data folder apart from your
real ones.

## Gates

Run these before you open a pull request:

```sh
npm test
npx vue-tsc --noEmit
npm run lint
npm run format:check
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The capture tests start a real browser and must not run in parallel, so run
them with `cargo test --workspace -- --test-threads=1`.

The licence gate (`cargo deny check ...`, `npm run licenses:npm`,
`npm run notices:check`) arrives with the licence task and will be added to
this list.

## Making a change

- New logic comes with a test.
- User-visible text goes through i18n. Every locale (`en`, `de`, `fr`, `pl`)
  has the same keys; `src/locales/locales.test.ts` enforces it.
- Keep Shotix generic. Anything specific to one customer or site belongs in an
  importable example file, never in the code.

## Commits and pull requests

- Commits follow [Conventional Commits](https://www.conventionalcommits.org/)
  (`feat:`, `fix:`, `docs:`, ...), checked by `commitlint.config.mjs`. The
  changelog and release notes are built from them.
- Keep a pull request to one topic. The template asks what changed, why and
  how you checked it.

## Releases

Maintainers release from GitHub: Actions, then Release, then Run workflow with
the version bump. The workflow builds the installers, attaches the command line
archives and fills `CHANGELOG.md`.

## Licence

By contributing, you agree that your contribution is licensed under the
[MIT License](LICENSE), like the rest of the project.
