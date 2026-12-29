//! A test that runs an instance in this process gets the deadline of a test, not the 20 ms
//! of a live one.

use std::path::Path;

/// A file that takes [`config_text`](crate::common::plugins::config_text) reads it with
/// `plugins::config`, `plugins::parsed` or `plugins::load`, never with `Config` itself.
#[test]
fn a_test_never_reads_a_plugin_config_without_the_test_deadline() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it");
    let mut folders = vec![tests.clone()];
    let mut broken = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path != tests.join("common/plugin_config.rs") && loses_the_deadline(&path) {
                broken.push(path);
            }
        }
    }
    assert!(
        broken.is_empty(),
        "use `plugins::parsed` or `plugins::load`: {broken:?}"
    );
}

fn loses_the_deadline(file: &Path) -> bool {
    let code = std::fs::read_to_string(file).unwrap();
    let has = |call: [&str; 2]| code.contains(&call.concat());
    has(["config_text", "("]) && (has(["Config::from_toml", "("]) || has(["Config::load", "("]))
}
