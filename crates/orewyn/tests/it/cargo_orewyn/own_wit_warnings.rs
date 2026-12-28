//! A plugin with its own contracts compiles its generated bindings inside `orewyn-sdk`;
//! they must not warn.
#![allow(clippy::unwrap_used, reason = "a test fails by panicking")]

use std::path::Path;
use std::process::Command;

use super::{checkout, succeeds};

#[test]
fn a_plugin_with_generated_bindings_builds_without_warnings() {
    succeeds(
        Command::new(env!("CARGO_BIN_EXE_cargo-orewyn"))
            .current_dir(checkout().join("test/plugins/flat"))
            .env(
                "CARGO_TARGET_DIR",
                Path::new(env!("CARGO_TARGET_TMPDIR")).join("own-wit"),
            )
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env("RUSTFLAGS", "-D warnings")
            .args(["orewyn", "build"]),
    );
}
