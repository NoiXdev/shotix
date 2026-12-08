fn main() {
    skip_sidecar_outside_tauri_cli();
    tauri_build::build();
}

/// `tauri_build` copies the sidecar (`bundle.externalBin`, the `shotix` CLI)
/// to `target/<profile>/shotix`, the very path of the CLI crate's own binary.
/// In plain cargo builds (tests, clippy) that would overwrite the CLI under
/// test, and the sidecar may not even be built yet, so it is left out there.
/// Under the Tauri CLI, `scripts/build-sidecar.mjs` has built it first, and
/// the bundler takes it from `binaries/` either way.
fn skip_sidecar_outside_tauri_cli() {
    // Set by the Tauri CLI for every cargo build it runs.
    const TAURI_CLI: &str = "TAURI_CLI_VERBOSITY";
    println!("cargo:rerun-if-env-changed={TAURI_CLI}");
    if std::env::var_os(TAURI_CLI).is_none() && std::env::var_os("TAURI_CONFIG").is_none() {
        // SAFETY: the build script is single-threaded at this point.
        unsafe { std::env::set_var("TAURI_CONFIG", r#"{"bundle":{"externalBin":null}}"#) };
    }
}
