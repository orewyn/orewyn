//! Step 3 of a reload: compile the new packages through the cache, link
//! them, and build the plan that the kernel applies at the tick boundary.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::kernel::reload::{Change, ReloadPlan};
use crate::plugin::{Manifest, PluginId, WorldSelect};
use wasmtime::component::Component;

use super::checks::Candidate;
use super::kinds::{Kind, hash_of, kinds, manifest_of, package_of, record_of};
use super::live::Built;
use super::{Context, Live};
use crate::plugin::host::start::{self, Env, Provider};
use crate::plugin::host::{events, folders, load};

/// The change that replaces the code of a running plugin.
fn replace(
    ctx: &Context,
    live: &Live,
    env: &Env<'_>,
    component: &Component,
    manifest: &Manifest,
) -> Result<(Change, Provider), String> {
    let id = &manifest.id;
    let live_manifest = live.manifests.iter().find(|m| &m.id == id);
    let migrates = manifest.components.iter().any(|(name, def)| {
        live_manifest
            .and_then(|m| m.components.get(name))
            .is_some_and(|was| def.version > was.version)
    });
    if migrates && !start::has_migrate(&ctx.engine, component) {
        return Err(format!(
            "{id} raises a component version but exports no orewyn:lifecycle/migrate"
        ));
    }
    let shared = start::code(env, component, manifest).map_err(|e| format!("{id}: {e}"))?;
    let provider = live
        .providers
        .get(id)
        .cloned()
        .ok_or_else(|| format!("{id} is not a WebAssembly plugin"))?;
    let change = Change::Replace {
        manifest: manifest.clone(),
        code: shared,
    };
    Ok((change, provider))
}

/// A plugin that starts new: an added plugin, or one whose worlds change.
fn start_new(
    env: &Env<'_>,
    component: &Component,
    manifest: &Manifest,
    select: Option<&WorldSelect>,
    restart: bool,
) -> Result<(Change, Provider), String> {
    let id = &manifest.id;
    let w = start::wasm(env, component, manifest, select).map_err(|e| format!("{id}: {e}"))?;
    let change = if restart {
        Change::Restart(w.slot)
    } else {
        Change::Add(w.slot)
    };
    Ok((change, w.provider))
}

/// What compiling and linking a set gives.
struct Compiled {
    changes: Vec<Change>,
    registers: Vec<(Manifest, Provider)>,
    removed: Vec<PluginId>,
    added: Vec<PluginId>,
    providers: BTreeMap<PluginId, Provider>,
}

/// Compiles the plugins of a set and makes their shared code and slots.
fn compile_set(
    ctx: &Context,
    live: &Live,
    c: &Candidate,
    kinds: &BTreeMap<PluginId, Kind>,
) -> Result<Compiled, String> {
    let env = Env {
        engine: &ctx.engine,
        limits: ctx.limits,
        raised: &c.inputs.settings.raised,
        registry: &ctx.registry,
        worlds: &ctx.worlds,
        state_max: ctx.settings.state_max_bytes,
        services: &ctx.services,
    };
    let mut compiled: BTreeMap<String, Component> = BTreeMap::new();
    let mut changes = Vec::new();
    let mut registers: Vec<(Manifest, Provider)> = Vec::new();
    let mut removed: Vec<PluginId> = Vec::new();
    let mut added: Vec<PluginId> = Vec::new();
    let mut providers = live.providers.clone();
    for (id, kind) in kinds {
        match kind {
            Kind::Remove => {
                changes.push(Change::Remove(id.clone()));
                removed.push(id.clone());
                providers.remove(id);
            }
            Kind::Replace | Kind::Add | Kind::Restart => {
                let (Some(pkg), Some(manifest)) = (package_of(c, id), manifest_of(c, id)) else {
                    return Err(format!("{id} has no package"));
                };
                if !compiled.contains_key(&pkg.file) {
                    compiled.insert(pkg.file.clone(), load::compile(&ctx.engine, pkg)?);
                }
                let Some(component) = compiled.get(&pkg.file) else {
                    continue;
                };
                if matches!(kind, Kind::Add | Kind::Restart) {
                    let restart = matches!(kind, Kind::Restart);
                    let select = c.placements.get(id);
                    let (change, provider) = start_new(&env, component, manifest, select, restart)?;
                    providers.insert(id.clone(), provider.clone());
                    if restart {
                        registers.push((manifest.clone(), provider));
                    } else {
                        added.push(id.clone());
                    }
                    changes.push(change);
                } else {
                    let (change, provider) = replace(ctx, live, &env, component, manifest)?;
                    registers.push((manifest.clone(), provider));
                    changes.push(change);
                }
            }
        }
    }
    Ok(Compiled {
        changes,
        registers,
        removed,
        added,
        providers,
    })
}

/// Builds the plan, or `None` when nothing that runs changes.
pub(crate) fn build(ctx: &Context, live: &Live, c: Candidate) -> Result<Option<Built>, String> {
    let kinds = kinds(live, &c);
    let Compiled {
        changes,
        registers,
        removed,
        added,
        providers,
    } = compile_set(ctx, live, &c, &kinds)?;
    if changes.is_empty() {
        return Ok(None);
    }
    // ponytail: a changed folder needs a restart. Upgrade path: swap the values in a reload.
    let folders =
        folders::load(&c.inputs.settings.dir, &c.manifests, &added).map_err(|e| e.to_string())?;
    ctx.services.settings_read(folders.values());
    let packages = &c.inputs.packages;
    let next = Live {
        settings: c.inputs.settings.clone(),
        manifests: c.manifests.clone(),
        natives: live.natives.clone(),
        files: packages
            .iter()
            .map(|p| (p.file.clone(), p.clone()))
            .collect(),
        config_text: c.inputs.config_text.clone(),
        hashes: packages
            .iter()
            .flat_map(|p| p.manifests.iter().map(|m| (m.id.clone(), hash_of(p))))
            .collect(),
        graph: c.graph.clone(),
        placements: c.placements.clone(),
        providers,
    };
    let (registry, worlds) = (Arc::clone(&ctx.registry), Arc::clone(&ctx.worlds));
    let (commit_registry, commit_worlds) = (Arc::clone(&registry), Arc::clone(&worlds));
    let commit_added: Vec<(Manifest, Provider)> = added
        .iter()
        .filter_map(|id| {
            Some((
                manifest_of(&c, id)?.clone(),
                next.providers.get(id)?.clone(),
            ))
        })
        .collect();
    let commit = Box::new(move || {
        commit_worlds.add_plugin_folders(folders);
        for (m, p) in registers.iter().chain(commit_added.iter()) {
            p.register(m, &commit_registry, &commit_worlds);
        }
        for id in &removed {
            commit_registry.remove_plugin(id.as_str());
        }
    });
    let rollback = Box::new(move || {
        for id in &added {
            registry.remove_plugin(id.as_str());
        }
    });
    let record = record_of(live, &c);
    let plan = ReloadPlan {
        graph: c.graph,
        changes,
        events: events::kernel_settings(&c.inputs.settings, &c.inputs.events)
            .map_err(|e| e.to_string())?,
        record,
        commit,
        rollback,
    };
    Ok(Some(Built { plan, next }))
}
