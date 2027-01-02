//! Step 3 of a reload: compile the new packages through the cache, link
//! them, and build the plan that the kernel applies at the tick boundary.

use crate::plugin::host::linker::Links;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::kernel::Worlds;
use crate::kernel::reload::{Change, ReloadPlan};
use crate::plugin::{Manifest, PluginId};
use wasmtime::component::Component;

use super::checks::Candidate;
use super::kinds::{Kind, kinds, manifest_of, package_of, record_of};
use super::live::Built;
use super::{Context, Live};
use crate::plugin::host::compile;
use crate::plugin::host::compile_threads::Urgency;
use crate::plugin::host::discover::Package;
use crate::plugin::host::start::{self, Env, Provider};
use crate::plugin::host::{events, folders};

/// The change that replaces the code of a running plugin.
fn replace(
    ctx: &Context,
    live: &Live,
    env: &Env<'_>,
    component: &Component,
    manifest: &Arc<Manifest>,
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
    let provider = live
        .providers
        .get(id)
        .cloned()
        .ok_or_else(|| format!("{id} is not a WebAssembly plugin"))?;
    let shared = start::code(env, component, manifest, Arc::clone(&provider.traps))
        .map_err(|e| format!("{id}: {e}"))?;
    let change = Change::Replace {
        manifest: Arc::clone(manifest),
        code: shared,
    };
    Ok((change, provider))
}

/// A plugin that starts new: an added plugin.
fn start_new(
    env: &Env<'_>,
    component: &Component,
    manifest: &Arc<Manifest>,
) -> Result<(Change, Provider), String> {
    let id = &manifest.id;
    let w = start::wasm(env, component, manifest).map_err(|e| format!("{id}: {e}"))?;
    Ok((Change::Add(w.slot), w.provider))
}

/// What compiling and linking a set gives.
struct Compiled {
    changes: Vec<Change>,
    registers: Vec<(Arc<Manifest>, Provider)>,
    removed: Vec<PluginId>,
    added: Vec<PluginId>,
    providers: BTreeMap<PluginId, Provider>,
}

/// Compiles the packages of the plugins that are new or replaced, all at the same time, by
/// file name.
fn compile_changed(
    ctx: &Context,
    c: &Candidate,
    kinds: &BTreeMap<PluginId, Kind>,
) -> Result<BTreeMap<String, Component>, String> {
    let changed = kinds
        .iter()
        .filter(|(_, kind)| matches!(kind, Kind::Replace | Kind::Add))
        .filter_map(|(id, _)| package_of(c, id).map(|p| (p.file.as_str(), p)));
    let dir = &c.inputs.settings.dir;
    let read = changed
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .map(|p| p.loaded(dir))
        .collect::<Result<Vec<_>, _>>()?;
    let packages: Vec<&Package> = read.iter().collect();
    let built = compile::all(&ctx.engine, &packages, Urgency::Reload)?;
    let mut compiled = BTreeMap::new();
    for (package, built) in packages.into_iter().zip(built) {
        built.log(&ctx.engine, &package.file);
        compiled.insert(package.file.clone(), built.component?);
    }
    Ok(compiled)
}

/// Compiles the plugins of a set and makes their shared code and slots.
fn compile_set(
    ctx: &Context,
    live: &Live,
    c: &Candidate,
    kinds: &BTreeMap<PluginId, Kind>,
    born: &Arc<Worlds>,
) -> Result<Compiled, String> {
    let env = Env {
        links: Links::default(),
        engine: &ctx.engine,
        limits: ctx.limits,
        raised: &c.inputs.settings.raised,
        registry: &ctx.registry,
        worlds: &ctx.worlds,
        born: Some(born),
        state_max: ctx.settings.state_max_bytes,
        services: &ctx.services,
    };
    let compiled = compile_changed(ctx, c, kinds)?;
    let mut changes = Vec::new();
    let mut registers: Vec<(Arc<Manifest>, Provider)> = Vec::new();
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
            Kind::Replace | Kind::Add => {
                let (Some(pkg), Some(manifest)) = (package_of(c, id), manifest_of(c, id)) else {
                    return Err(format!("{id} has no package"));
                };
                let Some(component) = compiled.get(&pkg.file) else {
                    continue;
                };
                if matches!(kind, Kind::Add) {
                    let (change, provider) = start_new(&env, component, manifest)?;
                    providers.insert(id.clone(), provider);
                    added.push(id.clone());
                    changes.push(change);
                } else {
                    let (change, provider) = replace(ctx, live, &env, component, manifest)?;
                    registers.push((Arc::clone(manifest), provider));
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
    // ponytail: a changed folder needs a restart. Upgrade path: swap the values in a reload.
    let new = kinds.iter().filter(|(_, k)| matches!(k, Kind::Add));
    let new: Vec<PluginId> = new.map(|(id, _)| id.clone()).collect();
    let folders =
        folders::load(&c.inputs.settings.dir, &c.manifests, &new).map_err(|e| e.to_string())?;
    // Before the new plugins start: they read their folders, and no log shows a secret.
    ctx.services.settings_read(folders.values());
    let born = ctx.worlds.view_with_folders(folders.clone());
    let Compiled {
        changes,
        registers,
        removed,
        added,
        providers,
    } = compile_set(ctx, live, &c, &kinds, &born)?;
    if changes.is_empty() {
        return Ok(None);
    }
    let packages = &c.inputs.packages;
    let next = Live {
        settings: c.inputs.settings.clone(),
        manifests: c.manifests.clone(),
        natives: live.natives.clone(),
        files: packages
            .iter()
            .map(|p| (p.file.clone(), p.kept()))
            .collect(),
        config_text: c.inputs.config_text.clone(),
        hashes: packages
            .iter()
            .flat_map(|p| p.manifests.iter().map(|m| (m.id.clone(), p.hash)))
            .collect(),
        graph: c.graph.clone(),
        providers,
        registry_data: live.registry_data.clone(),
    };
    let (registry, worlds) = (Arc::clone(&ctx.registry), Arc::clone(&ctx.worlds));
    let (commit_registry, commit_worlds) = (Arc::clone(&registry), Arc::clone(&worlds));
    let commit_added: Vec<(Arc<Manifest>, Provider)> = added
        .iter()
        .filter_map(|id| {
            Some((
                Arc::clone(manifest_of(&c, id)?),
                next.providers.get(id)?.clone(),
            ))
        })
        .collect();
    let commit = Box::new(move || {
        commit_worlds.add_plugin_folders(folders);
        for (m, p) in registers.iter().chain(commit_added.iter()) {
            p.register(m, &commit_registry);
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
