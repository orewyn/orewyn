//! Step 3 of a reload: compile the new packages through the cache, link
//! them, and build the plan that the kernel applies at the tick boundary.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_kernel::reload::{Change, ReloadPlan};
use loam_plugin::{Manifest, PluginId, Scope};
use wasmtime::component::Component;

use super::checks::Candidate;
use super::kinds::{Kind, hash_of, kinds, manifest_of, package_of, record_of};
use super::live::Built;
use super::{Context, Live};
use crate::factory::{Started, WasmFactory};
use crate::start::{Env, Provider};

/// Refuses a set that moves a plugin to another scope or other worlds.
fn refuse_rescoped(live: &Live, c: &Candidate) -> Result<(), String> {
    let rescoped: Vec<String> = c
        .graph
        .enabled
        .iter()
        .filter(|id| !live.natives.contains(id))
        .filter(|id| live.graph.enabled.contains(id))
        .filter(|id| {
            let (a, b) = (live.placements.get(id), c.placements.get(id));
            a.map(|p| (p.scope, format!("{:?}", p.select)))
                != b.map(|p| (p.scope, format!("{:?}", p.select)))
        })
        .map(ToString::to_string)
        .collect();
    if let Some(id) = rescoped.first() {
        return Err(format!(
            "the scope or the worlds of {id} changed; changing them while running is not supported yet"
        ));
    }
    Ok(())
}

/// The change that replaces the code of a running plugin.
fn replace(
    ctx: &Context,
    live: &Live,
    env: &Env<'_>,
    component: &Component,
    manifest: &Manifest,
) -> Result<(Change, Provider), String> {
    let id = &manifest.id;
    let shared = crate::start::code(env, component, manifest).map_err(|e| format!("{id}: {e}"))?;
    let provider = live
        .providers
        .get(id)
        .cloned()
        .ok_or_else(|| format!("{id} is not a WebAssembly plugin"))?;
    let factory: Option<Box<dyn loam_kernel::CopyFactory>> = (provider.scope != Scope::Instance)
        .then(|| {
            Box::new(WasmFactory {
                shared: Arc::clone(&shared),
                routes: Arc::clone(&provider.routes),
                hooks: crate::start::has_region_hooks(&ctx.engine, component),
            }) as Box<dyn loam_kernel::CopyFactory>
        });
    let change = Change::Replace {
        manifest: manifest.clone(),
        code: shared,
        factory,
    };
    Ok((change, provider))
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
        registry: &ctx.registry,
        worlds: &ctx.worlds,
        max_rounds: ctx.max_rounds,
        state_max: ctx.settings.state_max_bytes,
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
            Kind::Replace | Kind::Add => {
                let (Some(pkg), Some(manifest)) = (package_of(c, id), manifest_of(c, id)) else {
                    return Err(format!("{id} has no package"));
                };
                if !compiled.contains_key(&pkg.file) {
                    compiled.insert(pkg.file.clone(), crate::load::compile(&ctx.engine, pkg)?);
                }
                let Some(component) = compiled.get(&pkg.file) else {
                    continue;
                };
                let placement = c.placements.get(id);
                if matches!(kind, Kind::Add) {
                    if placement.is_some_and(|p| p.scope == Scope::Region) {
                        return Err(format!(
                            "{id} runs at region scope; adding it while running is not supported yet"
                        ));
                    }
                    let w = crate::start::wasm(&env, component, manifest, placement)
                        .map_err(|e| format!("{id}: {e}"))?;
                    added.push(id.clone());
                    providers.insert(id.clone(), w.provider);
                    let (slot, world) = match w.started {
                        Started::Slot(s) => (Some(s), None),
                        Started::World(wp) => (None, Some(wp)),
                    };
                    changes.push(Change::Add {
                        id: id.clone(),
                        slot,
                        world,
                    });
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
    refuse_rescoped(live, &c)?;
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
    let next = Live {
        settings: c.inputs.settings.clone(),
        manifests: c.manifests.clone(),
        natives: live.natives.clone(),
        files: c
            .inputs
            .packages
            .iter()
            .map(|p| (p.file.clone(), p.clone()))
            .collect(),
        config_text: c.inputs.config_text.clone(),
        hashes: c
            .inputs
            .packages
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
        for (m, p) in registers.iter().chain(commit_added.iter()) {
            if let Err(e) = p.register(m, &commit_registry, &commit_worlds) {
                tracing::error!(plugin = %m.id, "its contracts did not register: {e}");
            }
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
        events: crate::events::kernel_settings(&c.inputs.settings, &c.inputs.events)
            .map_err(|e| e.to_string())?,
        record,
        commit,
        rollback,
    };
    Ok(Some(Built { plan, next }))
}
