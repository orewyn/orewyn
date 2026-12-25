//! The packages that `cargo xtask plugins` builds, staged in a directory.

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

/// A directory with the server list package, `test:status`.
pub fn status_package() -> Dir {
    package_of("orewyn_test_status")
}

/// A directory with one built package, such as `orewyn_test_flat`.
pub fn package_of(name: &str) -> Dir {
    packages_of(&[name])
}

/// A directory with several built packages.
pub fn packages_of(names: &[&str]) -> Dir {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orewyn-package-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut requested = Vec::new();
    for name in names {
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../test/plugins/target/packages/{name}.wasm"));
        let bytes = std::fs::read(&from)
            .unwrap_or_else(|_| panic!("{} is missing: run `cargo xtask plugins`", from.display()));
        requested.extend(
            orewyn::plugin::manifests_from_wasm(&bytes)
                .expect("the package has manifests")
                .iter()
                .map(|m| {
                    (
                        m.id.to_string(),
                        m.permissions
                            .request
                            .iter()
                            .chain(&m.permissions.cluster_services)
                            .cloned()
                            .collect(),
                    )
                }),
        );
        std::fs::write(dir.join(format!("{name}.wasm")), bytes).unwrap();
    }
    Dir::from_parts(dir, requested)
}
