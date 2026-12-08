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

CI (`.github/workflows/ci.yml`) runs these; run them before you open a pull
request:

```sh
# Front end
npm run lint
npm run format:check
npx vue-tsc --noEmit
npm test

# Rust
npm run versions:check
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --lib --bins -- --test-threads=1
cargo llvm-cov -p shotix-core --lib --fail-under-lines 90 --ignore-filename-regex 'engine/'

# Capture and command line tests
cargo test -p shotix-core --test capture -- --test-threads=1
cargo test -p shotix-cli
```

Some tests start a real browser and assert that none is left behind, which a
parallel test's browser would break, so those runs use one thread. The first
run downloads that browser (the pinned `chrome-headless-shell`) into
`target/test-browser`; set `SHOTIX_TEST_CHROME` to use another one. The
capture tests download it if it is missing; the command line tests after them
expect it in place.

The coverage gate needs `cargo install cargo-llvm-cov --locked` and the
`llvm-tools-preview` component (`rustup component add llvm-tools-preview`). It
holds the core library, apart from the browser-driving `engine/` module that
the capture tests cover, to 90 % of lines.

On macOS and Windows, CI also builds the app (`npx tauri build --debug
--no-bundle`), runs clippy there, the app's unit tests and, on macOS, the menu
test (`cargo test -p shotix-app --test menu`).

Each crate states its own `version`, and `npm run versions:check` fails unless
the crates, `Cargo.lock` and `src-tauri/tauri.conf.json` agree with
`package.json`. Leave the versions alone: the release workflow sets them all.

The licence gate runs in CI as well:

```sh
cargo deny check licenses advisories bans sources
npm run licenses:npm
npm run notices:check
```

`cargo deny` is installed with `cargo install cargo-deny --locked`.

### Licence policy

Shotix is MIT licensed, so dependencies must carry a permissive licence: MIT,
Apache-2.0 (also with the LLVM exception), BSD-2-Clause, BSD-3-Clause, ISC, Zlib,
Unicode-3.0, Unicode-DFS-2016, 0BSD, CC0-1.0, BSL-1.0 or MPL-2.0. GPL, LGPL, AGPL,
SSPL and unlicensed packages are rejected. The Rust list lives in `deny.toml`, the
npm list in `scripts/npm-licenses.mjs`. An exception for one crate needs a
`[[licenses.exceptions]]` entry with a `# why:` comment; the only one today allows
CDLA-Permissive-2.0 for `webpki-root-certs` (CA certificate data). The npm gate
covers production dependencies only; dev-only tooling is outside it.

`THIRD-PARTY-NOTICES.md` is generated from the Rust dependency graph of the shipped
binaries and the production npm packages. After changing dependencies, run
`npm run notices` and commit the result; `npm run notices:check` fails when it is stale.

## Making a change

- New logic comes with a test.
- User-visible text goes through i18n. Every locale (`en`, `de`, `fr`, `pl`)
  has the same keys; `src/locales/locales.test.ts` enforces it.
- Keep Shotix generic. Anything specific to one customer or site belongs in an
  importable example file, never in the code.

## Commits and pull requests

- Commits follow [Conventional Commits](https://www.conventionalcommits.org/)
  (`feat:`, `fix:`, `docs:`, ...), checked by `commitlint.config.mjs`
  (`npx commitlint --from origin/main`). The changelog and release notes are
  built from them.
- Keep a pull request to one topic. The template asks what changed, why and
  how you checked it.

## Releases

Maintainers release from GitHub: Actions, then Release, then Run workflow with
the version bump. The workflow builds the installers, attaches the command line
archives and fills `CHANGELOG.md`.

## Licence

By contributing, you agree that your contribution is licensed under the
[MIT License](LICENSE), like the rest of the project.
