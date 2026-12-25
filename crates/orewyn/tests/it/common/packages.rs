//! The packages that `cargo xtask plugins` builds, staged in a directory.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test setup fails loudly"
)]

use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::SystemTime;

use super::plugins::{Dir, NEXT};

impl Dir {
    /// Approves the permissions of a plugin whose package the test writes itself.
    pub fn approve(mut self, id: &str, permissions: &[&str]) -> Self {
        let permissions = permissions.iter().map(|p| (*p).to_owned()).collect();
        self.requested.push((id.to_owned(), permissions));
        self
    }
}

/// A directory with the server list package, `test:status`.
pub fn status_package() -> Dir {
    package_of("orewyn_test_status")
}

/// A directory with one built package, such as `orewyn_test_flat`.
pub fn package_of(name: &str) -> Dir {
    packages_of(&[name])
}

/// A package that `cargo xtask plugins` built, by its path from the root of the workspace.
///
/// # Panics
///
/// If it is missing, or older than `wit/`: the host turns a plugin of another contract off,
/// and the test that loads it then fails for hearing nothing.
pub fn read(relative: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = root.join(relative);
    assert!(
        !older_than(&path, &root.join("wit")),
        "{} is older than wit/: run `cargo xtask plugins`",
        path.display()
    );
    fs::read(&path)
        .unwrap_or_else(|_| panic!("{} is missing: run `cargo xtask plugins`", path.display()))
}

/// Whether `file` was written before the last change to a file under `dir`. A missing
/// `file` is not older: reading it says that it is missing.
fn older_than(file: &Path, dir: &Path) -> bool {
    fs::metadata(file).is_ok_and(|m| m.modified().unwrap() < newest(dir))
}

fn newest(path: &Path) -> SystemTime {
    let own = fs::metadata(path).unwrap().modified().unwrap();
    if !path.is_dir() {
        return own;
    }
    fs::read_dir(path)
        .unwrap()
        .map(|entry| newest(&entry.unwrap().path()))
        .fold(own, SystemTime::max)
}

/// A directory with several built packages.
pub fn packages_of(names: &[&str]) -> Dir {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orewyn-package-{}-{n}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut requested = Vec::new();
    for name in names {
        let bytes = read(&format!("test/plugins/target/packages/{name}.wasm"));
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
        fs::write(dir.join(format!("{name}.wasm")), bytes).unwrap();
    }
    Dir::from_parts(dir, requested)
}

#[test]
fn a_package_older_than_the_contracts_is_stale() {
    let dir = std::env::temp_dir().join(format!("orewyn-stale-{}", std::process::id()));
    let wit = dir.join("wit/deps");
    fs::create_dir_all(&wit).unwrap();
    let package = dir.join("plugin.wasm");
    fs::write(&package, b"").unwrap();
    let contract = fs::File::create(wit.join("plugin.wit")).unwrap();
    let built = fs::metadata(&package).unwrap().modified().unwrap();
    let minute = std::time::Duration::from_mins(1);

    contract.set_modified(built + minute).unwrap();
    assert!(older_than(&package, &dir.join("wit")));

    // Built again after the change.
    let rebuilt = fs::File::options().write(true).open(&package).unwrap();
    rebuilt.set_modified(built + minute * 2).unwrap();
    assert!(!older_than(&package, &dir.join("wit")));
    fs::remove_dir_all(&dir).unwrap();
}
