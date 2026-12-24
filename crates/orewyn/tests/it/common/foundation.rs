//! The code of `templates/foundation`, built by `cargo xtask plugins`, with manifests that
//! a test can change.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test setup fails loudly")]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::plugins::Dir;

static NEXT: AtomicU32 = AtomicU32::new(0);

/// The ID of the plugin that is a foundation and an extension.
pub const ENGINE: &str = "acme:ff";
/// The ID of the extension that calls both engine contracts.
pub const CALLER: &str = "acme:ff-caller";

fn read(relative: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative);
    std::fs::read(&path)
        .unwrap_or_else(|_| panic!("{} is missing: run `cargo xtask plugins`", path.display()))
}

/// The manifest of the template's crate, with the plugin ID of the test.
fn manifest(crate_dir: &str, id: &str) -> String {
    let text = String::from_utf8(read(&format!(
        "templates/foundation/{crate_dir}/orewyn.toml"
    )))
    .unwrap();
    orewyn::plugin::documents_from_orewyn_toml(
        &text
            .replace("acme:template-caller", id)
            .replace("acme:template", id),
    )
    .unwrap()
}

/// The manifest of the engine as the template has it.
pub fn engine_manifest() -> String {
    manifest("engine", ENGINE)
}

/// A directory with the engine and the caller. `edit` changes the engine's manifest.
pub fn dir(edit: impl Fn(String) -> String) -> Dir {
    with_caller(edit, |m| m)
}

/// Like [`dir`], and `edit_caller` changes the caller's manifest too.
pub fn with_caller(edit: impl Fn(String) -> String, edit_caller: impl Fn(String) -> String) -> Dir {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path: PathBuf =
        std::env::temp_dir().join(format!("orewyn-foundation-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let mut requested = Vec::new();
    let parts = [
        (
            "0-engine.wasm",
            "foundation_engine",
            edit(engine_manifest()),
        ),
        (
            "1-caller.wasm",
            "foundation_caller",
            edit_caller(manifest("caller", CALLER)),
        ),
    ];
    for (file, name, text) in parts {
        let raw = read(&format!("test/plugins/target/packages/{name}.wasm"));
        // A manifest that is wrong on purpose is left to the host to refuse.
        if let Ok(list) = orewyn::plugin::manifests_from_section(text.as_bytes()) {
            for m in list {
                requested.push((
                    m.id.to_string(),
                    m.permissions.request.iter().cloned().collect(),
                ));
            }
        }
        std::fs::write(
            path.join(file),
            orewyn::plugin::wasm_with_manifests(&raw, &text),
        )
        .unwrap();
    }
    Dir::from_parts(path, requested)
}
