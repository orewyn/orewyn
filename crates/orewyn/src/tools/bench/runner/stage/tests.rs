use std::path::Path;

use super::stage;
use crate::config::{Config, plugin_values};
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

/// A constant password would let any local user type operator commands during a run.
#[test]
fn each_staging_has_its_own_rcon_password() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = Library::load(&root).unwrap_or_else(|e| panic!("{e}"));
    let mut scenario = lib
        .scenarios
        .values()
        .find(|s| !s.console.is_empty())
        .unwrap_or_else(|| panic!("no scenario types a command"))
        .clone();
    scenario.instance.plugins.clear();
    scenario.instance.template_chunks = None;
    let password = |name: &str| {
        let dir = root.join("target/orewyn-bench").join(name);
        let staged = stage(&root, &scenario, 1, &dir).unwrap_or_else(|e| panic!("{e}"));
        staged.rcon.map(|(_, password)| password)
    };
    assert_ne!(password("rcon-a"), password("rcon-b"));
}

/// A renamed package or config key must break a test, not a benchmark months later. The plugin
/// packages are not built here, so the config is staged without them, and each name is checked
/// against the manifests of the test plugins, some of which are workspaces of their own.
#[test]
fn every_scenario_names_built_plugins_and_stages_a_config_that_loads() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = Library::load(&root).unwrap_or_else(|e| panic!("{e}"));
    let built = manifests(&root.join("test/plugins"));
    for (id, scenario) in &lib.scenarios {
        let size = scenario.sizes.iter().copied().max().unwrap_or(0);
        let plugins = &scenario.instance.plugins;
        for spec in plugins {
            let name = format!("name = \"{}\"\n", spec.package);
            assert!(built.contains(&name), "{id}: no package {}", spec.package);
            let settings = spec.settings.replace("{size}", "1").replace("{i}", "0");
            plugin_values(&settings).unwrap_or_else(|e| panic!("{id}: {e}"));
        }
        let extra = scenario.instance.extra.as_deref().unwrap_or_default();
        for line in extra.lines() {
            let Some(generator) = line.strip_prefix("generator = ") else {
                continue;
            };
            let generator = generator.trim_matches('"');
            let listed = plugins.iter().any(|p| p.id == generator);
            assert!(
                listed || generator.starts_with("vanilla:") || generator == "orewyn:flat",
                "{id}: no plugin {generator}"
            );
        }
        let mut bare = scenario.clone();
        bare.instance.plugins.clear();
        bare.instance.template_chunks = None;
        let dir = root.join(format!(
            "target/orewyn-bench/stage-all/{}",
            id.replace(':', "-")
        ));
        let staged = stage(&root, &bare, size, &dir).unwrap_or_else(|e| panic!("{id}: {e}"));
        Config::load(&staged.config).unwrap_or_else(|e| panic!("{id}: {e}"));
    }
}

/// The `Cargo.toml` of every plugin directory below `dir`, one after the other.
fn manifests(dir: &Path) -> String {
    let mut all = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap_or_default();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().is_dir() && entry.file_name() != "target" {
            all += &manifests(&entry.path());
        }
    }
    all
}
