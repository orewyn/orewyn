//! Tells the library which host interfaces its world imports and exports.
//!
//! The world is a feature (`logging-extension`, `world-plugin`, ...). A
//! plugin with its own WIT is built by `cargo loam build`, which sets
//! `LOAM_BINDINGS` (the folder of the generated bindings) and names the
//! world that the plugin extends in `LOAM_BASE_WORLD`.

use std::env;

fn main() {
    println!("cargo:rerun-if-env-changed=LOAM_BASE_WORLD");
    println!("cargo:rerun-if-env-changed=LOAM_BINDINGS");
    let on = |f: &str| env::var_os(format!("CARGO_FEATURE_{f}")).is_some();
    let custom = env::var_os("LOAM_BINDINGS").is_some();
    if custom {
        println!("cargo:rustc-cfg=loam_custom_world");
    }
    let base = if custom {
        env::var("LOAM_BASE_WORLD").unwrap_or_else(|_| "logging-extension".to_owned())
    } else if on("SCOPED_PLUGIN") {
        "scoped-plugin".to_owned()
    } else if on("WORLD_PLUGIN") {
        "world-plugin".to_owned()
    } else if on("LOGGING_EXTENSION") {
        "logging-extension".to_owned()
    } else {
        "extension".to_owned()
    };
    if base != "extension" {
        println!("cargo:rustc-cfg=loam_log");
    }
    if base == "world-plugin" || base == "scoped-plugin" {
        println!("cargo:rustc-cfg=loam_worlds");
    }
    if base == "scoped-plugin" {
        println!("cargo:rustc-cfg=loam_scoped");
    }
}
