//! Starts the plugins that the graph lets run.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::PluginLimits;
use crate::kernel::{PluginSlot, WorldPlugin, Worlds};
use crate::plugin::contracts::Registry;
use crate::plugin::{Manifest, PluginId, Resolved};
use wasmtime::component::Component;

use crate::plugin::host::discover::Package;
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::factory::Started;
use crate::plugin::host::native::{NativeContext, NativeFoundation};
use crate::plugin::host::placement::Placement;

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
    /// The plugins that may have the limits that their manifest asks for.
    pub raised: &'a std::collections::BTreeSet<String>,
    /// `tick.max-call-rounds`.
    pub max_rounds: u32,
    /// `plugin-reload.state-max-mib`, in bytes.
    pub state_max: usize,
    /// The database and the structure search.
    pub services: Arc<crate::plugin::host::HostServices>,
}

/// The result: running slots, and the plugins that failed to start.
pub struct Loaded {
    /// The slots, in plugin-ID order, without any that failed or depend on one.
    pub slots: Vec<PluginSlot>,
    /// The plugins at world scope, which get a copy in each world.
    pub world_plugins: Vec<WorldPlugin>,
    /// Plugins that did not start, with the reason.
    pub failed: Vec<(PluginId, String)>,
    /// How to register the contracts of each WebAssembly plugin again.
    pub(crate) providers: BTreeMap<PluginId, crate::plugin::host::start::Provider>,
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
    let mut providers = BTreeMap::new();
    let env = crate::plugin::host::start::Env {
        engine,
        limits,
        raised: src.raised,
        registry,
        worlds: &src.worlds,
        max_rounds: src.max_rounds,
        state_max: src.state_max,
        services: &src.services,
    };
    for id in &graph.enabled {
        let Some(m) = src.manifests.iter().find(|m| &m.id == id) else {
            continue;
        };
        let load = tracing::info_span!("plugin.load", plugin.id = %id).entered();
        let started = match src.origins.get(id) {
            Some(Origin::Wasm(n)) => {
                let c = compiled.entry(*n).or_insert_with(|| {
                    let package = src.packages.get(*n).ok_or("its package is gone")?;
                    compile(engine, package)
                });
                let placement = src.placements.get(id);
                match c {
                    Ok(c) => crate::plugin::host::start::wasm(&env, c, m, placement).map(|w| {
                        providers.insert(id.clone(), w.provider);
                        w.started
                    }),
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
        drop(load);
        match started {
            Ok(Started::Slot(slot)) => slots.push(slot),
            Ok(Started::World(wp)) => world_plugins.push(wp),
            Err(reason) => {
                tracing::error!(
                    plugin.id = %id,
                    exception.message = %reason,
                    "the plugin did not start"
                );
                failed.push((id.clone(), reason));
            }
        }
    }
    drop_failed(graph, &failed, &mut slots, &mut world_plugins, registry);
    Loaded {
        slots,
        world_plugins,
        failed,
        providers,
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
                tracing::error!(
                    plugin.id = %dep,
                    "the plugin stays off because {id} did not start"
                );
            }
            registry.remove_plugin(&dep.to_string());
            if let Some(i) = slots.iter().position(|s| s.id() == &dep) {
                slots.remove(i).instance.disabled();
            }
            world_plugins.retain(|w| w.manifest.id != dep);
        }
    }
}

/// Compiles a package, through the cache when there is one, and logs which.
pub(crate) fn compile(engine: &HostEngine, pkg: &Package) -> Result<Component, String> {
    let before = engine.cache_dir().map(crate::plugin::host::cache::entries);
    let dir = engine
        .cache_dir()
        .map_or_else(String::new, |d| d.display().to_string());
    let started = crate::kernel::replay::clock::now();
    let c =
        Component::new(engine.engine(), &pkg.bytes).map_err(|e| format!("{}: {e:#}", pkg.file))?;
    let took = started.elapsed();
    match (
        before,
        engine.cache_dir().map(crate::plugin::host::cache::entries),
    ) {
        (Some(a), Some(b)) if a == b => {
            tracing::info!(
                plugin.package = %pkg.file,
                file.path = %dir,
                minecraft.operation.duration = took.as_secs_f64(),
                "package loaded from the cache, nothing compiled"
            );
        }
        (Some(_), _) => {
            tracing::info!(
                plugin.package = %pkg.file,
                file.path = %dir,
                minecraft.operation.duration = took.as_secs_f64(),
                "package compiled and cached"
            );
        }
        _ => {
            tracing::info!(
                plugin.package = %pkg.file,
                minecraft.operation.duration = took.as_secs_f64(),
                "package compiled"
            );
        }
    }
    Ok(c)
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
