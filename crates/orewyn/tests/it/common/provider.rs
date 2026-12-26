//! The code of `templates/provider`, built by `cargo xtask plugins`, with manifests that
//! a test can change.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test setup fails loudly")]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::packages::read;
use super::plugins::Dir;

static NEXT: AtomicU32 = AtomicU32::new(0);

/// The ID of the plugin that provides the engine contracts and hears events.
pub const ENGINE: &str = "acme:ff";
/// The ID of the plugin that calls both engine contracts.
pub const CALLER: &str = "acme:ff-caller";

/// The manifest of the template's crate, with the plugin ID of the test.
fn manifest(crate_dir: &str, id: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../templates/provider")
        .join(crate_dir)
        .join("orewyn.toml");
    let text = std::fs::read_to_string(path).unwrap();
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
        std::env::temp_dir().join(format!("orewyn-provider-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let mut requested = Vec::new();
    let parts = [
        ("0-engine.wasm", "provider_engine", edit(engine_manifest())),
        (
            "1-caller.wasm",
            "provider_caller",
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
