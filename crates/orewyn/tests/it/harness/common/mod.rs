//! What the harness tests share: the packages that `cargo xtask plugins` builds.

use std::path::PathBuf;

/// A package of `test/plugins/target/packages`, by crate name.
pub fn package(crate_name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages")
        .join(format!("{crate_name}.wasm"))
}

/// The plugin with every fault (`test/plugins/harness-faults`).
pub fn faults() -> PathBuf {
    package("orewyn_test_harness_faults")
}
