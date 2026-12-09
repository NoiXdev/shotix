# Parity report: `shotix` vs. `screenshot-app/shoot.mjs`

Date: 2026-12-08 · Plan 1, Task 9 · Branch `feat/shotix-v1`

## Result

The new engine creates **the same images** as the old tool on a local test
site of a CMS-based website. All 8 pairs have identical dimensions. Their pixels match
exactly, except for a 6-pixel, ±1 colour-value flicker that the old tool also
shows between two of its own runs.

The comparison found one regression, in **run time, not images**. A race in
the network-idle tracker sometimes made a shot wait out the whole 15 s
network-idle cap. Fixed in `c59e5c3`. After the fix, a full run takes as long
as with the old tool (16–17 s for both).

## Setup

| | Old | New |
|---|---|---|
| Tool | `node ~/_dev/screenshot-app/shoot.mjs` (run in place, unmodified) | `target/release/shotix` (`cargo build --release -p shotix-cli`) |
| Driver | Playwright 1.65.2 (Node v24.23.0) | chromiumoxide over CDP (rustc 1.99.1) |
| Browser | chromium-headless-shell rev 1255 = **Chrome for Testing 159.0.8154.6** (`~/Library/Caches/ms-playwright`) | **Chrome for Testing 158.0.8127.107** (pinned; `target/test-browser`, passed via `--chrome`) |
| Site-specific settings | hard-coded (cookie `intro_seen=1`, localStorage `site-theme`, hide `[x-data="toTop"]`) | `--preset examples/example.shotix.json` (same values) |
| Host | macOS 27.2.1, arm64 | same |

Site: a local test site of a CMS-based website, `https://shop.example.test/`
(self-signed cert).
Its page sitemap lists only four pages: `/`, `/datenschutz`,
`/formulardaten-loeschen` and `/mcp-demo`. `/mcp-demo` currently returns a
CMS exception (HTTP 500). The pages compared are therefore the home page and
`/datenschutz`.

Commands (`$S` = `/private/tmp/claude-501/s/542388317719/scratchpad/parity`):

```sh
node ~/_dev/screenshot-app/shoot.mjs https://shop.example.test/ https://shop.example.test/datenschutz \
  --theme light,dark --mobile --out $S/old
target/release/shotix https://shop.example.test/ https://shop.example.test/datenschutz \
  --theme light,dark --mobile --preset examples/example.shotix.json \
  --chrome target/test-browser/158.0.8127.107/chrome-headless-shell-mac-arm64/chrome-headless-shell \
  --out $S/new
```

Both tools use the default sizes `1520x949,390x774`, so each run creates 8 shots.

Comparison script: `/private/tmp/claude-501/s/542388317719/scratchpad/compare.py`
(Pillow + numpy). For each pair it checks the dimensions, counts the pixels
whose channel difference is greater than 16, and finds the exact maximum
difference. It also writes a side-by-side image (old | new | diff: the new image
dimmed, changed pixels in red) to `$S/compare/<name>_sbs.png`. The PNGs are not
committed.

## Per-pair results

Final run, after the fix in `c59e5c3`. Base name `shop.example.test_<page>_<width>_<theme>.png`.

| Page | Width | Theme | Old (w×h) | New (w×h) | Pixels > 16 | Byte-identical | Verdict |
|---|---|---|---|---|---|---|---|
| home | 1520 | light | 1520×2098 | 1520×2098 | 0 % | yes | equal |
| home | 1520 | dark | 1520×2098 | 1520×2098 | 0 % | no¹ | equal (noise) |
| home | 390 | light | 390×1926 | 390×1926 | 0 % | yes | equal |
| home | 390 | dark | 390×1926 | 390×1926 | 0 % | yes | equal |
| datenschutz | 1520 | light | 1520×949 | 1520×949 | 0 % | yes | equal |
| datenschutz | 1520 | dark | 1520×949 | 1520×949 | 0 % | yes | equal |
| datenschutz | 390 | light | 390×774 | 390×774 | 0 % | yes | equal |
| datenschutz | 390 | dark | 390×774 | 390×774 | 0 % | yes | equal |

¹ Six pixels at x 1518–1519, y 433–491 differ by 1 colour value. They lie on the
right edge of a form field's border. A second run of the **old** tool shows the
same flicker against the first old run, and that second old run is
byte-identical to the new image. The cause is anti-aliasing noise in the
browser, not the engine. The run before the fix was byte-identical on all 8
pairs.

Images: `$S/old/*.png`, `$S/new/*.png`, side-by-side `$S/compare/*_sbs.png`.

### Visual checklist

Checked by viewing the PNGs and the side-by-side images:

| Aspect | Finding |
|---|---|
| Dimensions | Identical for all 8 pairs (±0 px). |
| Dark theme applied | Yes, both tools. The `dark` shots use the dark palette, and so does the site's slider and footer. |
| Sticky header, top state | Identical. The header is in its transparent top state, and the page's first form label shows through it the same way in both tools. |
| Slider | Identical. The first slide (blue), arrows and dots are shown and the inner scroll is pinned. |
| Lazy images | The slider's `loading="lazy"` images (`blau.jpg` …) are loaded in both tools. |
| Cookie banner | Cookiebot's script is loaded from `consent.cookiebot.com`. No banner shows in either tool (built-in hide CSS). |
| To-top button | Not visible in either tool. |
| Intro skipped | No intro in either tool (see finding 2). |
| Reveal blocks | These pages have no reveal or scrollytelling blocks today, so there was nothing to compare. They are covered by the fixture test `reveal_blocks_visible`. |
| HTTP status warning | `/mcp-demo` (HTTP 500): both tools print `! HTTP 500 for https://shop.example.test/mcp-demo`. Their 1520×949 images are byte-identical. |

## Findings and fixes

### 1. Network-idle wait sometimes stalled for 15 s (engine regression, fixed)

**Symptom:** The first new run took 47 s, against 17 s for the old tool.
JSON events with timestamps showed that most shots took about 2 s, but one or
two shots per run took about 17 s. Which shots stalled changed from run to run.
The extra time was exactly the `NETWORK_IDLE_MAX` cap of 15 s. The images were
not affected.

**Root cause:** `NetworkIdle` subscribes to `requestWillBeSent`,
`loadingFinished` and `loadingFailed` through three separate chromiumoxide
listeners and merges them with `select_all`. The order across these streams is
not guaranteed. When a request's end was polled before its start, the end was
dropped as unknown, and the late start then stayed "in flight" forever.
Temporary instrumentation (not committed) confirmed this. Every stall matched
one `end-before-start` request id that was still in flight when the cap was
reached.

**Fix (`c59e5c3`, `fix(core): …`):** `InFlight` now remembers the ids of
requests that have ended. Chrome never reuses a request id within a page, so a
start that arrives after its end is ignored. Every end now counts as network
activity, because it may belong to a start that has not arrived yet. This
resets the quiet timer the way Playwright's own tracker does.

**Tests (TDD, failing first):**

- Unit tests `end_seen_before_its_start_does_not_leak` and
  `end_before_both_redirect_starts_does_not_leak` failed deterministically
  before the fix. The new test `an_end_without_a_start_is_still_network_activity`
  documents the new behaviour. The old `…_unknown_ends_are_ignored` assertion
  was replaced by `redirect_reuses_its_id`.
- Integration test `many_fast_requests_do_not_stall_network_idle` uses the
  fixture `requests.html`, which loads 1000 fast image requests. Before the fix
  it failed 3 times out of 4 (about 18 s each). After the fix it passed 5 times
  out of 5 (about 3.5 s each).

**After the fix:** two full runs on the test site took 17.3 s and 16.4 s, against 17.3 s for
the old tool.

### 2. On today's site, the preset's cookie and storage key change nothing (no action)

A new run of the home page at 1520 dark **without** the preset is
pixel-identical to the run with it. The reason is the site's inline scripts:

- The intro is only added when the `intro_seen` cookie is missing **and**
  `prefers-reduced-motion` is not `reduce`. Both tools emulate
  `reduce`, so the intro is skipped either way.
- When `localStorage['site-theme']` is not set, the theme follows
  `prefers-color-scheme`. Both tools emulate that too.

The preset values are therefore redundant on the current site, but harmless,
and they keep the old behaviour if the site changes. Fixture tests
`cookie_set_before_navigation` and `storage_theme_key_sets_theme` prove that
both settings reach the page.

### 3. Browser version difference (no action)

The old tool used Chrome 159.0.8154.6, the new one uses the pinned
158.0.8127.107. On these pages the two versions produce identical images, so
nothing in this comparison is caused by the version.

## Coverage

`cargo llvm-cov -p shotix-core --lib --summary-only` (cargo-llvm-cov 0.9.4),
unit tests only. The target is ≥ 90 % line coverage for the listed modules; all
of them meet it, so no new tests were needed.

| Module | Line coverage (unit) | Target met |
|---|---|---|
| settings.rs | 97.20 % | yes |
| urls.rs | 92.79 % | yes |
| library.rs | 96.24 % | yes |
| exchange.rs | 99.49 % | yes |
| update.rs | 100.00 % | yes |
| browser.rs | 92.99 % | yes |
| events.rs | 100.00 % | (not in the target) |
| paths.rs | 55.00 % | (not in the target; depends on OS directories) |
| engine/* | 24–61 % | (excluded; covered by the integration tests) |

Including the capture integration tests
(`cargo llvm-cov -p shotix-core --summary-only -- --test-threads=1`):
`engine/mod.rs` 96.51 %, `engine/page.rs` 95.95 %,
`engine/network_idle.rs` 96.33 %, total for `shotix-core` 95.40 % of lines.
