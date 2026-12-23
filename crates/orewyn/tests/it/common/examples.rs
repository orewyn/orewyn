//! The example packages that `cargo xtask plugins` builds, staged in a directory.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test setup fails loudly"
)]

use std::path::Path;
use std::sync::atomic::Ordering;

use super::plugins::{Dir, NEXT};

/// A directory with the example package that `cargo xtask plugins` builds.
pub fn example() -> Dir {
    example_of("orewyn_example_status")
}

/// A directory with one built example package, such as `orewyn_example_flat`.
pub fn example_of(name: &str) -> Dir {
    examples_of(&[name])
}

/// A directory with several built example packages.
pub fn examples_of(names: &[&str]) -> Dir {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orewyn-example-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut requested = Vec::new();
    for name in names {
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../plugins/target/packages/{name}.wasm"));
        let bytes = std::fs::read(&from)
            .unwrap_or_else(|_| panic!("{} is missing: run `cargo xtask plugins`", from.display()));
        requested.extend(
            orewyn_plugin::manifests_from_wasm(&bytes)
                .expect("the example package has manifests")
                .iter()
                .map(|m| {
                    (
                        m.id.to_string(),
                        m.permissions.request.iter().cloned().collect(),
                    )
                }),
        );
        std::fs::write(dir.join(format!("{name}.wasm")), bytes).unwrap();
    }
    Dir::from_parts(dir, requested)
}
