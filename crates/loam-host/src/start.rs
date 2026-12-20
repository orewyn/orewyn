//! Starts one WebAssembly plugin: its instance or its copy factory.

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use loam_config::PluginLimits;
use loam_contracts::Registry;
use loam_contracts::generated::{CONTRACTS, provide_dynamic};
use loam_kernel::{PluginSlot, ScopeContext, WorldPlugin, Worlds};
use loam_plugin::Manifest;
use wasmtime::component::Component;

use crate::cell::{Cell, Routes, WasmPlugin, WasmProvider};
use crate::copy::Shared;
use crate::engine::HostEngine;
use crate::factory::{Started, WasmFactory};
use crate::linker;
use crate::placement::Placement;
use crate::routed::RoutedProvider;

/// Whether the component exports the merge and split hooks.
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
        let version = CONTRACTS
            .iter()
            .find(|c| c.id == contract)
            .map_or_else(String::new, |c| c.version.to_owned());
        let provider: Arc<dyn loam_contracts::DynContract> = match cell {
            Some(cell) => Arc::new(WasmProvider {
                cell: Arc::clone(cell),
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
        provide_dynamic(registry, contract, &manifest.id.to_string(), provider)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(crate) fn wasm(
    engine: &HostEngine,
    component: &Component,
    manifest: &Manifest,
    limits: PluginLimits,
    registry: &Arc<Registry>,
    worlds: &Arc<Worlds>,
    (placement, max_rounds): (Option<&Placement>, u32),
) -> Result<Started, String> {
    let linker = linker::build(engine.engine(), component, manifest, registry, worlds)?;
    let shared = Arc::new(Shared {
        engine: engine.engine().clone(),
        component: component.clone(),
        linker,
        manifest: manifest.clone(),
        limits,
        max_rounds,
        ticks: engine.ticks(),
    });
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
    provide_all(manifest, registry, worlds, cell.as_ref(), (scope, &routes))?;
    match (cell, placement) {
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
            Ok(Started::Slot(slot))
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
                Ok(Started::World(wp.at_region()))
            } else {
                Ok(Started::World(wp))
            }
        }
        (None, None) => Err("no placement".to_owned()),
    }
}
