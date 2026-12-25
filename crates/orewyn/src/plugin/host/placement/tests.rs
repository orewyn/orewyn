//! The placement of foundations, extensions and plugins that are both.

use super::*;

fn manifest(id: &str, kind: &str, provides: bool) -> Manifest {
    let provides = if provides {
        "[provides]\n\"test:engine-motion/api\" = \"1.0\"\n"
    } else {
        ""
    };
    Manifest::parse(&format!(
        "id = \"{id}\"\nversion = \"1.0.0\"\nkind = {kind}\n{provides}[scaling]\nsafe = [\"region\"]\n"
    ))
    .unwrap_or_else(|e| panic!("{e}"))
}

fn place(m: &Manifest, preset: Preset, scope: Option<&str>) -> Placement {
    let mut settings = PluginSettings {
        mode: crate::config::InstanceMode::Standalone,
        log_levels: BTreeMap::new(),
        namespaces: BTreeMap::new(),
        dir: std::path::PathBuf::new(),
        cache_dir: std::path::PathBuf::new(),
        approve_all: true,
        toggles: BTreeMap::new(),
        approved: BTreeMap::new(),
        scopes: BTreeMap::new(),
        worlds: BTreeMap::new(),
        bands: BTreeMap::new(),
        hosts: BTreeMap::new(),
        raised: std::collections::BTreeSet::default(),
        preset,
    };
    if let Some(s) = scope {
        settings.scopes.insert(m.id.to_string(), s.to_owned());
    }
    let id = m.id.clone();
    let mut out = decide(
        std::slice::from_ref(m),
        std::slice::from_ref(&id),
        &settings,
        &WorldSet::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    out.remove(&id).unwrap_or_else(|| panic!("no placement"))
}

#[test]
fn the_performance_preset_puts_a_foundation_and_a_plugin_that_is_both_at_region_scope() {
    for kind in ["\"foundation\"", "[\"foundation\", \"extension\"]"] {
        let m = manifest("acme:engine", kind, true);
        assert_eq!(place(&m, Preset::Performance, None).scope, Scope::Region);
        // An explicit scope wins over the preset.
        assert_eq!(
            place(&m, Preset::Performance, Some("instance")).scope,
            Scope::Instance
        );
    }
    let ext = manifest("acme:logic", "\"extension\"", false);
    assert_eq!(
        place(&ext, Preset::Performance, None).scope,
        Scope::Instance
    );
}

#[test]
fn a_plugin_with_the_kind_foundation_runs_in_every_world_by_default() {
    let default = WorldSet::default().default;
    let both = manifest("acme:engine", "[\"foundation\", \"extension\"]", true);
    assert_eq!(place(&both, Preset::None, None).select, WorldSelect::All);
    let ext = manifest("acme:logic", "\"extension\"", false);
    assert_eq!(
        place(&ext, Preset::None, None).select,
        WorldSelect::Patterns(vec![default])
    );
}
