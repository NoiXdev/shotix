# Job subfolder and always-on-top window — design

Addendum to `2026-12-08-shotix-design.md`. Approved by the user on 2026-12-09.

## Intent

1. Runs in the app overwrite or mix with earlier runs in the same output
   folder. Users want each run ("job") in a folder of its own, named so they
   find it again.
2. Users capture while working in another app and want the Shotix window to
   stay visible on top of other windows.

## Goals

- **Job subfolder** — a screenshot setting `subfolder` (bool):
  - On: each run writes to `<out>/<name>`, created when the run starts, that
    is once the browser runs.
  - `<name>` is `<collection name> YYYY-MM-DD HH-MM-SS` (local time) when the
    run belongs to a collection, else `YYYY-MM-DD HH-MM-SS`.
  - The collection name is made safe for file systems: control characters and
    `/ \ : * ? " < > |` become `-`, leading dots and whitespace and trailing
    dots and whitespace are dropped, at most 80 characters (code points). A
    Windows device name (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`,
    `LPT1`–`LPT9`, before the first dot, any case) gets a leading `_`. A name
    that ends up empty counts as no name. The app's hint shows the name the
    same way.
  - If the folder exists already, ` (2)`, ` (3)`, … is appended.
  - The run's `Event::Start` / `Summary` report the job folder, so "Open
    folder" opens it. A run cancelled or failed before it starts (browser
    not started) creates no folder; its `End` reports the base folder and it
    sends no `Start`.
  - Defaults: on for the app (`Settings::gui_default`), off for the CLI and
    for any settings that lack the field (`Settings::default`, serde default).
  - Saved like every other screenshot setting: in presets, collections,
    working settings and exchange files.
  - CLI: `--subfolder` / `--no-subfolder` (conflicting), overriding the preset
    or collection, as `--mobile` / `--no-mobile` do. The CLI names the job
    after the collection given with `--collection` (library or exchange file).
- **Always on top** — an app setting `alwaysOnTop` (bool, default off) in the
  library, beside the update check. It applies at once when toggled and on
  every start, as soon as the front end has loaded the library.

## Non-goals

- No custom name pattern for the subfolder.
- No menu item for always-on-top (setting only).
- No per-preset always-on-top.

## Constraints

- Public texts (UI strings, user docs) name no tech stack.
- UI strings in de, en, pl, fr.
- Library and exchange files from before this change still load: missing
  fields take the defaults above.
- Licence gate: any new crate must pass `cargo deny`; `chrono` (MIT/Apache-2.0,
  already in `Cargo.lock`) is the time source.

## Approaches

Naming — chosen with the user: collection name + time (findable by name and
time). Rejected: time only (says nothing about what was captured), custom
pattern (more UI and failure cases).

Defaults — chosen with the user: on in the app, off in the CLI, so scripts
that expect a fixed folder keep working.

Where the folder is made — in `shotix-core`'s engine, so app and CLI share
the naming and the collision rule. The host passes the job name in `Job`.

Always-on-top — applied in Rust (`WebviewWindow::set_always_on_top`) via a
command, so the window needs no extra capability. The front end calls it
after loading the library and whenever the setting changes.

## Left to the builder

Exact UI copy and placement within the settings panel; the shape of the
pure naming function and its tests.
