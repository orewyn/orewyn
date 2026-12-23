//! Starts one WebAssembly plugin: its instance or its copy factory.

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use loam_config::PluginLimits;
use loam_contracts::Registry;
use loam_contracts::generated::{CONTRACTS, provide_dynamic};
use loam_kernel::{PluginSlot, ScopeContext, WorldPlugin, Worlds};
use loam_plugin::Manifest;
use wasmtime::component::Component;

use crate::cell::{Cell, Routes, WasmProvider};
use crate::copy::Shared;
use crate::engine::HostEngine;
use crate::factory::{Started, WasmFactory};
use crate::linker;
use crate::placement::Placement;
use crate::routed::RoutedProvider;
use crate::wasm_plugin::WasmPlugin;

/// Whether the component exports the merge and split hooks.
pub(crate) fn has_region_hooks(engine: &HostEngine, component: &Component) -> bool {
    has_hooks(engine, component)
}

fn has_hooks(engine: &HostEngine, component: &Component) -> bool {
    component
        .component_type()
        .exports(engine.engine())
        .any(|(name, _)| name.split('@').next() == Some(crate::cell::HOOKS))
}

/// Registers each contract that the plugin provides: a provider that calls the
/// one instance, or one that routes by handle to the copies.
fn provide_all(
    manifest: &Manifest,
    registry: &Arc<Registry>,
    worlds: &Arc<Worlds>,
    cell: Option<&Arc<Mutex<Cell>>>,
    (scope, routes): (loam_plugin::Scope, &Arc<Routes>),
) -> Result<(), String> {
    for contract in manifest.provides.keys() {
        let known = CONTRACTS.iter().find(|c| c.id == contract);
        // A contract that the plugin defines in its own WIT has the version of the manifest.
        let version = known.map_or_else(
            || {
                manifest
                    .provides
                    .get(contract)
                    .map_or_else(String::new, ToString::to_string)
            },
            |c| c.version.to_owned(),
        );
        let provider: Arc<dyn loam_contracts::DynContract> = match cell {
            Some(cell) => Arc::new(WasmProvider {
                cell: Arc::clone(cell),
                spares: Arc::clone(
                    &cell
                        .lock()
                        .map_err(|_| "the plugin lock is poisoned".to_owned())?
                        .spares,
                ),
                contract: contract.clone(),
                version,
            }),
            None => Arc::new(RoutedProvider {
                region: scope == loam_plugin::Scope::Region,
                routes: Arc::clone(routes),
                worlds: Arc::clone(worlds),
                contract: contract.clone(),
                version,
            }),
        };
        let plugin = manifest.id.to_string();
        if known.is_some() {
            provide_dynamic(registry, contract, &plugin, provider)
        } else {
            registry.insert_plugin_defined(contract, &plugin, provider)
        }
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// What a reload needs to register the contracts of a plugin again.
#[derive(Clone)]
pub(crate) struct Provider {
    pub(crate) cell: Option<Arc<Mutex<Cell>>>,
    pub(crate) routes: Arc<Routes>,
    pub(crate) scope: loam_plugin::Scope,
}

impl Provider {
    /// Registers the contracts of `manifest`, after removing those of its plugin.
    pub(crate) fn register(
        &self,
        manifest: &Manifest,
        registry: &Arc<Registry>,
        worlds: &Arc<Worlds>,
    ) -> Result<(), String> {
        registry.remove_plugin(&manifest.id.to_string());
        provide_all(
            manifest,
            registry,
            worlds,
            self.cell.as_ref(),
            (self.scope, &self.routes),
        )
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
    pub(crate) registry: &'a Arc<Registry>,
    pub(crate) worlds: &'a Arc<Worlds>,
    pub(crate) max_rounds: u32,
    pub(crate) state_max: usize,
    pub(crate) database: &'a Arc<crate::db::PluginDb>,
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
        env.database,
    )?;
    if !has_state(env.engine, component) {
        tracing::info!(
            plugin = %manifest.id,
            "the plugin has no state hooks (loam:lifecycle/state): it loses its memory state at a reload and after a trap"
        );
    }
    Ok(Arc::new(Shared {
        engine: env.engine.engine().clone(),
        component: component.clone(),
        linker,
        manifest: manifest.clone(),
        limits: env.limits,
        max_rounds: env.max_rounds,
        clock: env.engine.clock(),
        state_max: env.state_max,
    }))
}

/// Whether the component exports the state hooks.
pub(crate) fn has_state(engine: &HostEngine, component: &Component) -> bool {
    component
        .component_type()
        .exports(engine.engine())
        .any(|(name, _)| name == crate::lifecycle::STATE)
}

/// Whether the component exports the migration hook.
pub(crate) fn has_migrate(engine: &HostEngine, component: &Component) -> bool {
    component
        .component_type()
        .exports(engine.engine())
        .any(|(name, _)| name == crate::lifecycle::MIGRATE)
}

pub(crate) fn wasm(
    env: &Env<'_>,
    component: &Component,
    manifest: &Manifest,
    placement: Option<&Placement>,
) -> Result<Wasm, String> {
    let (engine, limits, registry, worlds) = (env.engine, env.limits, env.registry, env.worlds);
    let _ = limits;
    let shared = code(env, component, manifest)?;
    let scope = placement.map_or(loam_plugin::Scope::Instance, |p| p.scope);
    let world_scope = scope != loam_plugin::Scope::Instance;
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
    let provider = Provider {
        cell: cell.clone(),
        routes: Arc::clone(&routes),
        scope,
    };
    provide_all(manifest, registry, worlds, cell.as_ref(), (scope, &routes))?;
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
            if scope == loam_plugin::Scope::Region {
                if !hooks {
                    tracing::info!(
                        plugin = %manifest.id,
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
