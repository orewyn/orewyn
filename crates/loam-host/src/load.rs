//! Starts the plugins that the graph lets run.

use std::collections::BTreeMap;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use loam_config::PluginLimits;
use loam_contracts::Registry;
use loam_contracts::generated::{CONTRACTS, provide_dynamic};
use loam_kernel::{PluginSlot, ScopeContext, WorldPlugin, Worlds};
use loam_plugin::{Manifest, PluginId, Resolved};
use wasmtime::component::Component;

use crate::cell::{Cell, RoutedProvider, Routes, WasmPlugin, WasmProvider};
use crate::copy::Shared;
use crate::discover::Package;
use crate::engine::HostEngine;
use crate::factory::{Started, WasmFactory};
use crate::linker;
use crate::native::{NativeContext, NativeFoundation};
use crate::placement::Placement;

/// Where a plugin's code comes from.
pub enum Origin {
    /// Package number in the list of packages.
    Wasm(usize),
    /// Compiled into the binary.
    Native,
}

/// What `load` needs.
pub struct Sources<'a> {
    /// The manifests of every plugin found.
    pub manifests: &'a [Manifest],
    /// Where each comes from.
    pub origins: &'a BTreeMap<PluginId, Origin>,
    /// The packages.
    pub packages: &'a [Package],
    /// The native foundations, by plugin ID.
    pub natives: BTreeMap<PluginId, Box<dyn NativeFoundation>>,
    /// The scope of each enabled plugin and where it is enabled.
    pub placements: &'a BTreeMap<PluginId, Placement>,
    /// The worlds that host contracts reach.
    pub worlds: Arc<Worlds>,
}

/// The result: running slots, and the plugins that failed to start.
pub struct Loaded {
    /// The slots, in plugin-ID order, without any that failed or depend on one.
    pub slots: Vec<PluginSlot>,
    /// The plugins at world scope, which get a copy in each world.
    pub world_plugins: Vec<WorldPlugin>,
    /// Plugins that did not start, with the reason.
    pub failed: Vec<(PluginId, String)>,
}

/// Starts every enabled plugin in plugin-ID order. A plugin that fails to
/// start is logged and dropped, with every plugin that needs it.
pub fn load(
    graph: &Resolved,
    mut src: Sources<'_>,
    engine: &HostEngine,
    limits: PluginLimits,
    registry: &Arc<Registry>,
) -> Loaded {
    let mut compiled: BTreeMap<usize, Result<Component, String>> = BTreeMap::new();
    let mut slots = Vec::new();
    let mut world_plugins = Vec::new();
    let mut failed: Vec<(PluginId, String)> = Vec::new();
    for id in &graph.enabled {
        let Some(m) = src.manifests.iter().find(|m| &m.id == id) else {
            continue;
        };
        let started = match src.origins.get(id) {
            Some(Origin::Wasm(n)) => {
                let c = compiled
                    .entry(*n)
                    .or_insert_with(|| compile(engine, &src.packages[*n]));
                let placement = src.placements.get(id);
                match c {
                    Ok(c) => wasm(engine, c, m, limits, registry, &src.worlds, placement),
                    Err(e) => Err(e.clone()),
                }
            }
            Some(Origin::Native) => native(src.natives.remove(id), m, registry).map(|slot| {
                Started::Slot(match src.placements.get(id) {
                    Some(p) => slot.selecting(p.select.clone()),
                    None => slot,
                })
            }),
            None => Err("no code was found".to_owned()),
        };
        match started {
            Ok(Started::Slot(slot)) => slots.push(slot),
            Ok(Started::World(wp)) => world_plugins.push(wp),
            Err(reason) => {
                tracing::error!(plugin = %id, "the plugin did not start: {reason}");
                failed.push((id.clone(), reason));
            }
        }
    }
    drop_failed(graph, &failed, &mut slots, &mut world_plugins, registry);
    Loaded {
        slots,
        world_plugins,
        failed,
    }
}

fn drop_failed(
    graph: &Resolved,
    failed: &[(PluginId, String)],
    slots: &mut Vec<PluginSlot>,
    world_plugins: &mut Vec<WorldPlugin>,
    registry: &Registry,
) {
    for (id, _) in failed {
        for dep in graph.disabling(id) {
            if dep != *id {
                tracing::error!(plugin = %dep, "the plugin stays off because {id} did not start");
            }
            registry.remove_plugin(&dep.to_string());
            if let Some(i) = slots.iter().position(|s| s.id() == &dep) {
                slots.remove(i).instance.disabled();
            }
            world_plugins.retain(|w| w.manifest.id != dep);
        }
    }
}

fn compile(engine: &HostEngine, pkg: &Package) -> Result<Component, String> {
    Component::new(engine.engine(), &pkg.bytes).map_err(|e| format!("{}: {e:#}", pkg.file))
}

fn wasm(
    engine: &HostEngine,
    component: &Component,
    manifest: &Manifest,
    limits: PluginLimits,
    registry: &Arc<Registry>,
    worlds: &Arc<Worlds>,
    placement: Option<&Placement>,
) -> Result<Started, String> {
    let linker = linker::build(engine.engine(), component, manifest, registry, worlds)?;
    let shared = Arc::new(Shared {
        engine: engine.engine().clone(),
        component: component.clone(),
        linker,
        manifest: manifest.clone(),
        limits,
    });
    let world_scope = placement.is_some_and(|p| p.scope == loam_plugin::Scope::World);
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
    for contract in manifest.provides.keys() {
        let version = CONTRACTS
            .iter()
            .find(|c| c.id == contract)
            .map_or_else(String::new, |c| c.version.to_owned());
        let provider: Arc<dyn loam_contracts::DynContract> = match &cell {
            Some(cell) => Arc::new(WasmProvider {
                cell: Arc::clone(cell),
                contract: contract.clone(),
                version,
            }),
            None => Arc::new(RoutedProvider {
                routes: Arc::clone(&routes),
                worlds: Arc::clone(worlds),
                contract: contract.clone(),
                version,
            }),
        };
        provide_dynamic(registry, contract, &manifest.id.to_string(), provider)
            .map_err(|e| e.to_string())?;
    }
    match (cell, placement) {
        (Some(cell), p) => {
            let mut slot = PluginSlot::new(
                manifest.clone(),
                Box::new(WasmPlugin {
                    cell,
                    traps,
                    route: None,
                }),
            );
            if let Some(p) = p {
                slot = slot.selecting(p.select.clone());
            }
            Ok(Started::Slot(slot))
        }
        (None, Some(p)) => Ok(Started::World(WorldPlugin::new(
            manifest.clone(),
            p.select.clone(),
            Box::new(WasmFactory { shared, routes }),
        ))),
        (None, None) => Err("no placement".to_owned()),
    }
}

fn native(
    f: Option<Box<dyn NativeFoundation>>,
    manifest: &Manifest,
    registry: &Arc<Registry>,
) -> Result<PluginSlot, String> {
    let f = f.ok_or_else(|| "the foundation was not given".to_owned())?;
    let ctx = NativeContext {
        plugin: manifest.id.clone(),
        registry: Arc::clone(registry),
    };
    let instance = f.start(&ctx)?;
    Ok(PluginSlot::new(manifest.clone(), instance))
}
