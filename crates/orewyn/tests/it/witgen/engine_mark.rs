//! A plugin cannot define an engine contract.
#![allow(clippy::unwrap_used, reason = "tests")]

use std::fs;
use std::path::PathBuf;

use orewyn::tools::witgen::plugin::{PluginWorld, bindings};

fn spec(mark: &str) -> Result<String, String> {
    let platform = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../wit");
    let dir = std::env::temp_dir().join(format!("orewyn-witgen-engine-{}", mark.replace(' ', "-")));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("api.wit"),
        format!(
            "package acme:mine@1.0.0;\n\n/// orewyn:contract {mark}\ninterface api {{\n  ping: func() -> result<string, string>;\n}}\n"
        ),
    )
    .unwrap();
    let wit = [dir];
    let exports = ["acme:mine/api".to_owned()];
    bindings(
        &PluginWorld {
            platform: &platform,
            wit: &wit,
            base: "extension",
            imports: &[],
            exports: &exports,
        },
        "orewyn::world",
    )
    .map_err(|e| format!("{e:#}"))
}

#[test]
fn the_engine_mark_in_a_plugins_own_wit_is_refused() {
    let why = spec("engine exclusive").unwrap_err();
    assert!(
        why.contains("acme:mine/api") && why.contains("cannot define an engine contract"),
        "{why}"
    );
}

#[test]
fn an_ordinary_mark_still_works() {
    assert!(spec("exclusive").is_ok());
}
