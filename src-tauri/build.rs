//! Tauri build script. Runs `tauri-build` codegen (parses `tauri.conf.json`, embeds capabilities
//! and, on Windows, the app manifest/resources) before the crate is compiled.

fn main() {
    // Re-run if the embedded frontend assets change, so the bundler never ships stale content.
    println!("cargo:rerun-if-changed=frontend-dist");
    tauri_build::build();
}
