//! Starts one WebAssembly plugin: its instance or its copy factory.

use std::collections::BTreeSet;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use crate::config::PluginLimits;
use crate::kernel::{PluginSlot, ScopeContext, WorldPlugin, Worlds};
use crate::plugin::Manifest;
use crate::plugin::contracts::Registry;
use wasmtime::component::Component;

use crate::plugin::host::cell::{Cell, Routes};
use crate::plugin::host::copy::Shared;
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::factory::{Started, WasmFactory};
use crate::plugin::host::linker;
use crate::plugin::host::placement::Placement;
use crate::plugin::host::wasm_plugin::WasmPlugin;

mod provide;

pub(crate) use provide::Provider;
use provide::{own_copy, provide_all};

/// Whether the component exports the merge and split hooks.
pub(crate) fn has_region_hooks(engine: &HostEngine, component: &Component) -> bool {
    has_hooks(engine, component)
}

fn has_hooks(engine: &HostEngine, component: &Component) -> bool {
    component
        .component_type()
        .exports(engine.engine())
        .any(|(name, _)| name.split('@').next() == Some(crate::plugin::host::cell::HOOKS))
}

fn exports(engine: &HostEngine, component: &Component, (name, version): (&str, &str)) -> bool {
    let name = format!("{name}@{version}");
    component
        .component_type()
        .exports(engine.engine())
        .any(|(export, _)| export == name)
}

/// Refuses a plugin that claims blocks without the export that its hooks need.
fn check_claims(
    engine: &HostEngine,
    component: &Component,
    manifest: &Manifest,
) -> Result<(), String> {
    use crate::plugin::host::claim_call::{BEHAVIOUR, BEHAVIOUR_VERSION, STATION, STATION_VERSION};
    let claims = |station| {
        let mut hooks = manifest.blocks.values().flatten();
        hooks.any(|h| h.station() == station)
    };
    let needed = [
        (claims(false), (BEHAVIOUR, BEHAVIOUR_VERSION)),
        (claims(true), (STATION, STATION_VERSION)),
    ];
    match needed
        .into_iter()
        .find(|&(claimed, export)| claimed && !exports(engine, component, export))
    {
        Some((_, (name, _))) => Err(format!(
            "it claims blocks (`[blocks]`) but exports no {name}"
        )),
        None => Ok(()),
    }
}

/// A started WebAssembly plugin and the handle to register its contracts.
pub(crate) struct Wasm {
    pub(crate) started: Started,
    pub(crate) provider: Provider,
}

/// What the plugin code needs from the host, besides the component.
pub(crate) struct Env<'a> {
    pub(crate) engine: &'a HostEngine,
    pub(crate) limits: PluginLimits,
    /// The plugins that may have the limits that their manifest asks for.
    pub(crate) raised: &'a BTreeSet<String>,
    pub(crate) registry: &'a Arc<Registry>,
    pub(crate) worlds: &'a Arc<Worlds>,
    pub(crate) max_rounds: u32,
    pub(crate) state_max: usize,
    pub(crate) services: &'a Arc<crate::plugin::host::HostServices>,
}

/// Links the component for one plugin ID: the code that every copy shares.
pub(crate) fn code(
    env: &Env<'_>,
    component: &Component,
    manifest: &Manifest,
) -> Result<Arc<Shared>, String> {
    let linker = linker::build(
        env.engine.engine(),
        component,
        manifest,
        env.registry,
        env.worlds,
        env.services,
    )?;
    if !has_state(env.engine, component) {
        tracing::info!(
            plugin.id = %manifest.id,
            "the plugin has no state hooks (orewyn:lifecycle/state): it loses its memory state at a reload and after a trap"
        );
    }
    Ok(Arc::new(Shared {
        engine: env.engine.engine().clone(),
        component: component.clone(),
        linker,
        manifest: manifest.clone(),
        limits: limits_of(env, manifest),
        max_rounds: env.max_rounds,
        telemetry: Arc::clone(&env.services.telemetry),
        clock: env.engine.clock(),
        state_max: env.state_max,
    }))
}

/// The limits of one plugin: the instance's, raised to what its manifest asks
/// for when the config allows it.
fn limits_of(env: &Env<'_>, manifest: &Manifest) -> PluginLimits {
    let asked = manifest.limits;
    let raised = env.limits.raised(asked.hard_deadline_ms, asked.memory_mib);
    if raised == env.limits {
        return raised;
    }
    let (plugin, ms) = (&manifest.id, raised.hard_deadline.as_millis());
    let mib = raised.memory_mib;
    if env.raised.contains(&plugin.to_string()) {
        tracing::info!(
            plugin.id = %plugin,
            "the plugin has raised limits: {ms} ms and {mib} MiB for each call"
        );
        return raised;
    }
    tracing::warn!(plugin.id = %plugin, "the plugin asks for {ms} ms and {mib} MiB for each call and keeps the instance's limits; \
         set `raise-limits = true` in its `[plugins]` table to allow it");
    env.limits
}

/// Whether the component exports the state hooks.
pub(crate) fn has_state(engine: &HostEngine, component: &Component) -> bool {
    component
        .component_type()
        .exports(engine.engine())
        .any(|(name, _)| name == crate::plugin::host::lifecycle::STATE)
}

/// Whether the component exports the migration hook.
pub(crate) fn has_migrate(engine: &HostEngine, component: &Component) -> bool {
    component
        .component_type()
        .exports(engine.engine())
        .any(|(name, _)| name == crate::plugin::host::lifecycle::MIGRATE)
}

pub(crate) fn wasm(
    env: &Env<'_>,
    component: &Component,
    manifest: &Manifest,
    placement: Option<&Placement>,
) -> Result<Wasm, String> {
    let (engine, registry, worlds) = (env.engine, env.registry, env.worlds);
    check_claims(engine, component, manifest)?;
    let shared = code(env, component, manifest)?;
    let scope = placement.map_or(crate::plugin::Scope::Instance, |p| p.scope);
    let world_scope = scope != crate::plugin::Scope::Instance;
    let hooks = has_hooks(engine, component);
    let routes = Arc::new(Routes::default());
    let traps = Arc::new(AtomicU32::new(0));
    let cell = if world_scope {
        None
    } else {
        Some(Arc::new(Mutex::new(Cell::new(
            Arc::clone(&shared),
            Arc::clone(&traps),
            ScopeContext::instance(),
        )?)))
    };
    let own = own_copy(&shared, manifest, scope)?.map(|c| Arc::new(Mutex::new(c)));
    let provider = Provider {
        cell: cell.clone(),
        routes: Arc::clone(&routes),
        scope,
        own,
        next_own: None,
    };
    provide_all(manifest, registry, worlds, &provider)?;
    let started = match (cell, placement) {
        (Some(cell), p) => {
            let mut slot = PluginSlot::new(
                manifest.clone(),
                Box::new(WasmPlugin {
                    cell,
                    traps,
                    route: None,
                    hooks,
                }),
            );
            if let Some(p) = p {
                slot = slot.selecting(p.select.clone());
            }
            Started::Slot(slot)
        }
        (None, Some(p)) => {
            let wp = WorldPlugin::new(
                manifest.clone(),
                p.select.clone(),
                Box::new(WasmFactory {
                    shared,
                    routes,
                    hooks,
                }),
            );
            if scope == crate::plugin::Scope::Region {
                if !hooks {
                    tracing::info!(
                        plugin.id = %manifest.id,
                        "the plugin exports no region hooks: a copy that is dropped in a merge or split loses its in-memory state; components survive"
                    );
                }
                Started::World(wp.at_region())
            } else {
                Started::World(wp)
            }
        }
        (None, None) => return Err("no placement".to_owned()),
    };
    Ok(Wasm { started, provider })
}
