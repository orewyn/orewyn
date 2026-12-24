//! Step 2 of a reload: read the new manifests and check the whole set
//! against the plugins that run. Any failure refuses the set and changes
//! nothing.

use std::collections::{BTreeMap, BTreeSet};

use crate::config::PluginSettings;
use crate::plugin::{Manifest, PluginId, Resolved};

use super::{Context, Live};
use crate::plugin::host::collect::collect;
use crate::plugin::host::discover::{Package, discover};
use crate::plugin::host::placement::{self, Placement};
use crate::plugin::host::plan::{initial_off, plan};

/// What a reload set is made of: every package and the plugin settings.
pub(crate) struct Inputs {
    pub(crate) packages: Vec<Package>,
    pub(crate) settings: PluginSettings,
    pub(crate) events: crate::config::EventSettings,
    pub(crate) config_text: Option<String>,
}

/// The plugins that the files and the config would make run.
pub(crate) struct Candidate {
    pub(crate) inputs: Inputs,
    pub(crate) manifests: Vec<Manifest>,
    pub(crate) graph: Resolved,
    pub(crate) placements: BTreeMap<PluginId, Placement>,
}

/// Reads the plugin directory and the config file as they are now.
pub(crate) fn read_inputs(ctx: &Context, live: &Live) -> Result<Inputs, String> {
    let (mut settings, events, config_text) = match &ctx.config_path {
        None => (live.settings.clone(), ctx.events.clone(), None),
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("the config file cannot be read: {e}"))?;
            let config = crate::config::Config::from_toml(&text)
                .map_err(|e| format!("the config file is not valid: {e}"))?;
            (config.plugins, config.events, Some(text))
        }
    };
    // The directories do not move while the instance runs.
    settings.dir.clone_from(&live.settings.dir);
    settings.cache_dir.clone_from(&live.settings.cache_dir);
    // Nor does its role: a changed `mode` applies at the next start.
    settings.proxy = live.settings.proxy;
    let packages = discover(&settings.dir).map_err(|e| e.to_string())?;
    Ok(Inputs {
        packages,
        settings,
        events,
        config_text,
    })
}

/// The inputs that a recorded reload set makes, on top of the plugins that run.
pub(crate) fn inputs_from_record(
    live: &Live,
    ctx: &Context,
    record: &crate::kernel::replay::ReloadRecord,
) -> Result<Inputs, String> {
    let mut files = live.files.clone();
    for f in &record.files {
        match &f.bytes {
            None => {
                files.remove(&f.name);
            }
            Some(bytes) => {
                let manifests = crate::plugin::manifests_from_wasm(bytes)
                    .map_err(|e| format!("{}: {e}", f.name))?;
                files.insert(
                    f.name.clone(),
                    Package {
                        file: f.name.clone(),
                        bytes: bytes.clone(),
                        manifests,
                    },
                );
            }
        }
    }
    let (mut settings, events, config_text) = match &record.config {
        None => (
            live.settings.clone(),
            ctx.events.clone(),
            live.config_text.clone(),
        ),
        Some(text) => {
            let config = crate::config::Config::from_toml(text)
                .map_err(|e| format!("the recorded config is not valid: {e}"))?;
            (config.plugins, config.events, Some(text.clone()))
        }
    };
    settings.dir.clone_from(&live.settings.dir);
    settings.cache_dir.clone_from(&live.settings.cache_dir);
    // Nor does its role: a changed `mode` applies at the next start.
    settings.proxy = live.settings.proxy;
    Ok(Inputs {
        packages: files.into_values().collect(),
        settings,
        events,
        config_text,
    })
}

/// Checks everything that a reload set would change.
pub(crate) fn candidate(ctx: &Context, live: &Live, inputs: Inputs) -> Result<Candidate, String> {
    let Inputs {
        packages,
        settings,
        events,
        config_text,
    } = inputs;
    let (mut manifests, _, _) = collect(&packages, Vec::new()).map_err(|e| e.to_string())?;
    manifests.extend(
        live.manifests
            .iter()
            .filter(|m| live.natives.contains(&m.id))
            .cloned(),
    );
    // A package that is gone stays in the graph as a plugin that is off, so
    // that its dependents are disabled with it instead of failing the set.
    let gone: Vec<Manifest> = live
        .manifests
        .iter()
        .filter(|m| !live.natives.contains(&m.id) && !manifests.iter().any(|n| n.id == m.id))
        .cloned()
        .collect();
    let gone_ids: Vec<PluginId> = gone.iter().map(|m| m.id.clone()).collect();
    manifests.extend(gone);
    let mut off = initial_off(&manifests, &settings).map_err(|e| e.to_string())?;
    for id in gone_ids {
        off.insert(id, "turned off: its package was removed".to_owned());
    }
    keep_natives(live, &settings, &mut off);
    let (graph, report) = plan(&manifests, &off, &settings, &events).map_err(|e| e.to_string())?;
    for w in &report.warnings {
        tracing::warn!("{w}");
    }
    if !report.errors.is_empty() {
        return Err(format!("plugins would conflict:\n{report}"));
    }
    unapproved(live, &packages, &off)?;
    unexpected(live, &graph, &manifests, &off)?;
    super::schema::check(live, &manifests, &graph.enabled.iter().cloned().collect())?;
    let placements = placement::decide(&manifests, &graph.enabled, &settings, &ctx.world_set)
        .map_err(|e| e.to_string())?;
    Ok(Candidate {
        inputs: Inputs {
            packages,
            settings,
            events,
            config_text,
        },
        manifests,
        graph,
        placements,
    })
}

/// A native foundation keeps the state it started in: a change to its
/// toggle applies at the next start.
fn keep_natives(live: &Live, settings: &PluginSettings, off: &mut BTreeMap<PluginId, String>) {
    for id in &live.natives {
        let was_on = live.graph.enabled.contains(id);
        let off_now = off.contains_key(id);
        if was_on != off_now {
            continue;
        }
        tracing::warn!(
            plugin = %id,
            "the config changes the native foundation {id}; a native foundation changes only with a restart, so this applies at the next start"
        );
        if was_on {
            off.remove(id);
        } else {
            off.insert(
                id.clone(),
                "turned off at the start; a change applies at the next start".to_owned(),
            );
        }
    }
    let _ = settings;
}

/// A plugin that runs must not lose an approval, and a plugin that the set
/// adds or changes must not ask for one that the config does not give.
fn unapproved(
    live: &Live,
    packages: &[Package],
    off: &BTreeMap<PluginId, String>,
) -> Result<(), String> {
    for (id, why) in off {
        let new_hash = packages
            .iter()
            .find(|p| p.manifests.iter().any(|m| &m.id == id))
            .map(|p| crate::model::hash_bytes(&p.bytes));
        let in_set = live.graph.enabled.contains(id) || new_hash != live.hashes.get(id).copied();
        if in_set && why.starts_with("permissions not approved") {
            return Err(format!(
                "{id} would run without {}; approve it in the config first",
                why.trim_start_matches("permissions not approved: ")
            ));
        }
    }
    Ok(())
}

/// Plugins may leave only because the admin turned them off or removed
/// them, with the plugins that cannot run without them. Anything else, such
/// as a contract that a dependent needs, refuses the set.
fn unexpected(
    live: &Live,
    graph: &Resolved,
    manifests: &[Manifest],
    off: &BTreeMap<PluginId, String>,
) -> Result<(), String> {
    let present: BTreeSet<&PluginId> = manifests.iter().map(|m| &m.id).collect();
    let mut allowed: BTreeSet<PluginId> = BTreeSet::new();
    for id in &live.graph.enabled {
        let explicit =
            !present.contains(id) || off.get(id).is_some_and(|w| w.starts_with("turned off"));
        if explicit {
            allowed.extend(live.graph.disabling(id));
        }
    }
    for id in &live.graph.enabled {
        if graph.enabled.contains(id) || allowed.contains(id) {
            continue;
        }
        let why = graph
            .disabled
            .iter()
            .find(|d| &d.plugin == id)
            .map_or("a plugin it needs is gone", |d| d.reason.as_str());
        return Err(format!("{id} would be disabled: {why}"));
    }
    Ok(())
}
