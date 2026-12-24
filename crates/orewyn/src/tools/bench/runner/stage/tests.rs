use std::path::Path;

use super::stage;
use crate::tools::bench::library::Library;

/// A cache that outlives a run would make the first run compile the plugins and the later
/// ones not: the baseline is the first run, so the cost above it would be wrong.
#[test]
fn a_run_keeps_no_plugin_cache() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = Library::load(&root).unwrap_or_else(|e| panic!("{e}"));
    let scenario = lib
        .scenario("core:status")
        .unwrap_or_else(|e| panic!("{e}"));
    let dir = root.join("target/orewyn-bench/stage-test");
    let staged = stage(&root, scenario, 0, &dir).unwrap_or_else(|e| panic!("{e}"));
    let config = std::fs::read_to_string(staged.config).unwrap_or_default();
    assert!(config.contains("cache-dir = \"\""), "{config}");
}
