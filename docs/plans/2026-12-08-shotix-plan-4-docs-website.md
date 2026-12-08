# Shotix Plan 4 — User docs and website Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Shotix user documentation in `~/_dev/noix-docs` and a project page (DE + EN) on `~/_dev/noix.dev`, each prepared on a local branch and building cleanly.

**Architecture:** Content files only. They follow the existing Radarix entries in both Astro sites:
- `noix-docs`: sidebar in `astro.config.mjs`, product card in `src/data/products.ts`;
- `noix.dev`: the `projects` collection in `src/content/projects/{de,en}/`.

**Tech Stack:** Astro (Starlight in noix-docs), Markdown.

**Spec:** `docs/specs/2026-12-08-shotix-design.md`

**Depends on:** Plans 1–3. The docs describe the real behaviour; take the screenshots from the built app (Plan 2 Task 7).

## Global Constraints

- **No tech stack in any text**: no Tauri, Rust, Chromium, Chrome for Testing, CDP, Vue, brix, Playwright. "Shotix downloads a browser engine once on first launch (about 150 MB)" is the wording for the setup step. User-facing names: the app "Shotix", the command `shotix`.
- `noix-docs` is in **English**, like every product there. `noix.dev` has DE and EN entries.
- Do not touch the current state of either repo. `noix-docs` sits on `docs/brix-functions` with untracked files: leave them where they are. Create the branch from `main` with `git switch -c docs/shotix main` only if that does not carry or clobber the untracked files; otherwise use `git worktree add ../noix-docs-shotix -b docs/shotix main`. Same pattern for `noix.dev` with branch `feat/shotix`. No commits unless approved, never push.
- Links: docs root `https://docs.noix.dev/shotix/`, repo `https://github.com/NoiXdev/shotix`, releases `https://github.com/NoiXdev/shotix/releases`. Project page paths: DE `/projekte/shotix`, EN `/en/projects/shotix`.
- Platforms (user terms): `macOS 13+`, `Windows 10+`, `Linux`, `Homebrew`.

## Review Focus

1. **A reader who arrives at a guide page from search** without the introduction: every page says in one line what Shotix is and links to the install page. Check: `grep -L "getting-started/install" src/content/docs/shotix/**/*.md` returns no guide pages (Task 1).
2. **Windows SmartScreen warning on first launch**: the install page explains "More info → Run anyway" with the reason (unsigned). Check: present in `install.md` (Task 1).
3. **Cookies with secrets in exported collections**: the collections page warns that exported files contain cookies in plain text and must not be shared if a cookie is a session or login cookie. Check: present (Task 1).
4. **Offline or corporate networks blocking the browser download**: the troubleshooting page explains the "Own browser" setting and `SHOTIX_CHROME`. Check: present (Task 1).
5. **Broken internal links**: the site build fails on them, or a link checker finds none. Check: `npm run build` plus the Starlight link validation if configured (Tasks 1–2).

---

### Task 1: noix-docs — Shotix section

**Files (in noix-docs on `docs/shotix`):**
- Create `src/content/docs/shotix/`:
  - `getting-started/introduction.md`, `getting-started/install.md`, `getting-started/first-screenshots.md`;
  - `guide/collections-and-presets.md`, `guide/options.md`, `guide/command-line.md`, `guide/updates.md`;
  - `reference/settings.md`, `reference/troubleshooting.md`, `reference/changelog.md`.
- Create images under `src/assets/shotix/`, or wherever the Radarix pages keep theirs (check `grep -rn "radarix" src/content/docs/radarix | grep -i png`).
- Modify: `astro.config.mjs` (a sidebar group as for Radarix: Getting started / Guide / Reference, autogenerate), `src/data/products.ts` (an entry after Radarix: `slug 'shotix'`, `category 'desktop'`, `runsOn 'macOS 13+ · Windows 10+ · Linux'`, links to the three sections, `repo`, `site: \`${SITE}/en/projects/shotix\``), and `src/content/docs/index.mdx` if it lists products by hand.

Page contents:
- **introduction**: what it does; who it is for (developers and everyone else); what stays on the computer (no account, no telemetry; it contacts only the captured sites, GitHub for the update check, and the one-off browser download); a feature tour with the idle screenshot.
- **install**:
  - macOS via Homebrew (`brew install --cask noixdev/tap/shotix`, which also installs the `shotix` command) or the DMG;
  - Windows installer with the SmartScreen steps;
  - Linux .deb/.rpm/AppImage and the separate command-line archive;
  - the first-launch browser setup.
- **first-screenshots**: URLs, sizes, colour scheme, Run, where the files land and how they are named (`<host>_<page>_<width>_<theme>.png`).
- **collections-and-presets**: the concepts, the save dialog and its checkbox, linked vs own settings, what happens when a preset is deleted, export/import and conflicts, the plain-text cookie warning, the example example file as a template for site-specific settings (described generically, without naming the agency).
- **options**: every advanced setting with when to use it (pixel density, extra wait, mobile below 768 px, hide selectors, cookies, the localStorage key for the colour scheme, output folder, browser).
- **command-line**: every flag from Plan 1 Task 8 with examples (the three from the old README, adapted), `--collection`, `--preset`, `--json` with an event example, exit codes, CI usage with the Linux archive.
- **updates**: the notice, the switch, what is sent (nothing but a request to GitHub).
- **settings** (reference): table of all settings with defaults for app and command line.
- **troubleshooting**:
  - blocked download → own browser / `SHOTIX_CHROME`;
  - cookie banner still visible → hide selector;
  - animations or sliders → extra wait;
  - self-signed certificates are accepted (local development sites);
  - very long pages;
  - where the library file lives per OS and the recovered `.broken-` file.
- **changelog**: links to GitHub releases (as Radarix does).

- [ ] **Step 1:** Create the branch per the Global Constraints. Expected: `git status` shows only the pre-existing untracked files.
- [ ] **Step 2:** Write the pages and the config entries. Take the app screenshots (idle, advanced, done, save dialog, light mode, `en`) from the Plan 2 Task 7 build.
- [ ] **Step 3:** Run `npm ci` (if needed), `npm run check` and `npm run build`. Expected: both succeed with no broken-link warnings for `shotix/`.
- [ ] **Step 4:** Run the Review Focus checks 1–4 (`grep`s). Then `grep -rinE "tauri|rust|chrom|cdp|vue|brix|playwright" src/content/docs/shotix` → no matches, except the word "Chrome" in the own-browser instructions (allowed: it names a browser the user installs, not our stack).
- [ ] **Step 5:** Run `npm run dev`, open `/shotix/getting-started/introduction/`, and click through every page once.
- [ ] **Step 6:** Leave staged; commit only if approved: `docs(shotix): add user documentation`.

### Task 2: noix.dev — project page

**Files (in noix.dev on `feat/shotix`):**
- Create: `src/content/projects/de/shotix.md`, `src/content/projects/en/shotix.md`
- Create: the brand assets where the site keeps project logos (check how `radarix` gets its icon: `grep -rn "radarix" src --include=*.astro --include=*.ts`). Copy `brand/logo/shotix-mark.svg`, the app icon and the banner from the Shotix repo accordingly.
- Optional (left to the implementer): a launch blog post `src/content/blog/{de,en}/shotix.md` with `project: shotix`.

Frontmatter (both languages, schema in `src/content.config.ts`):
- `slug: shotix`, `title: Shotix`, `category: desktop`, `status: live`, `license: MIT`, `year: 2026`, `featured: false`, `order` after Radarix, `updated: <date of release>`;
- `repo`, `docs`, `download` per the Global Constraints;
- `platforms: ["macOS 13+", "Windows 10+", "Linux", "Homebrew"]`;
- `tagline` DE „Ganze Webseiten als Screenshot, in allen Größen, hell und dunkel.“, EN "Full-page website screenshots at every size, light and dark.";
- `summary`, `audience`;
- `alternatives`: the browser's own full-page capture (when one page at one size is enough), a hand-written test script (when it is already part of an automated test suite);
- `faq` (free? install? does it need an account? which sites? can I script it? where are my settings? Windows warning?);
- `keywords` (DE: „Website Screenshot ganze Seite“, „Full-Page Screenshot Mac“, „Screenshots mehrere Auflösungen“, „Dark Mode Screenshot“ …; EN equivalents).

Body: "What it is about / Worum es geht" and a feature section, in the tone of `radarix.md`.

- [ ] **Step 1:** Create the branch (pattern as Task 1).
- [ ] **Step 2:** Write both entries and place the assets.
- [ ] **Step 3:** Run `npm run check && npm run build`. Expected: success; `dist/projekte/shotix/index.html` and `dist/en/projects/shotix/index.html` exist.
- [ ] **Step 4:** Run `grep -inE "tauri|rust|chrom|cdp|vue|brix|playwright" src/content/projects/*/shotix.md`. Expected: no matches.
- [ ] **Step 5:** Run `npm run dev` and view both pages and the project index in light and dark.
- [ ] **Step 6:** Leave staged; commit only if approved: `feat(projects): add shotix`.
