//! Tells the library which host interfaces its world imports and exports.
//!
//! The world is a feature (`logging-extension`, `world-plugin`, ...). A
//! plugin with its own WIT is built by `cargo orewyn build`, which sets
//! `OREWYN_BINDINGS` (the folder of the generated bindings) and names the
//! world that the plugin extends in `OREWYN_BASE_WORLD`.

use std::env;

fn main() {
    println!("cargo:rerun-if-env-changed=OREWYN_BASE_WORLD");
    println!("cargo:rerun-if-env-changed=OREWYN_BINDINGS");
    let on = |f: &str| env::var_os(format!("CARGO_FEATURE_{f}")).is_some();
    let custom = env::var_os("OREWYN_BINDINGS").is_some();
    if custom {
        println!("cargo:rustc-cfg=orewyn_custom_world");
    }
    let base = if custom {
        env::var("OREWYN_BASE_WORLD").unwrap_or_else(|_| "logging-extension".to_owned())
    } else if on("BLOCK_PLUGIN") {
        "block-plugin".to_owned()
    } else if on("STATEFUL_WORLD_PLUGIN") {
        "stateful-world-plugin".to_owned()
    } else if on("WORLD_PLUGIN") {
        "world-plugin".to_owned()
    } else if on("LOGGING_EXTENSION") {
        "logging-extension".to_owned()
    } else {
        "extension".to_owned()
    };
    if base != "extension" {
        println!("cargo:rustc-cfg=orewyn_log");
    }
    if matches!(
        base.as_str(),
        "world-plugin" | "stateful-world-plugin" | "block-plugin"
    ) {
        println!("cargo:rustc-cfg=orewyn_worlds");
    }
    if base == "block-plugin" {
        println!("cargo:rustc-cfg=orewyn_blocks");
    }
    if base == "stateful-world-plugin" {
        println!("cargo:rustc-cfg=orewyn_stateful");
    }
}
