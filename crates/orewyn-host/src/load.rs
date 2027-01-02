//! Starts the plugins that the graph lets run, side by side where none of them can tell.

use crate::plugin::logs::{self, Held};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::config::PluginLimits;
use crate::kernel::{PluginSlot, Worlds};
use crate::plugin::contracts::Registry;
use crate::plugin::{Manifest, PluginId, Resolved};
use wasmtime::component::Component;

use crate::plugin::host::discover::Package;
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::linker::Links;
use crate::plugin::host::native::{NativeContext, NativePlugin};
use crate::plugin::host::start::{Env, Provider};

mod code;
mod order;
mod timed;
mod turns;

use code::components;
use timed::timed;
use turns::Work;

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
    pub manifests: &'a [Arc<Manifest>],
    /// Where each comes from.
    pub origins: &'a BTreeMap<PluginId, Origin>,
    /// The packages.
    pub packages: &'a [Package],
    /// The native plugins, by plugin ID.
    pub natives: BTreeMap<PluginId, Box<dyn NativePlugin>>,
    /// The worlds that host contracts reach.
    pub worlds: Arc<Worlds>,
    /// The plugins that may have the limits that their manifest asks for.
    pub raised: &'a BTreeSet<String>,
    /// `plugin-reload.state-max-mib`, in bytes.
    pub state_max: usize,
    /// `plugins.threads`: how many plugins start at the same time; 0 is as many as there
    /// are cores.
    pub threads: usize,
    /// The database and the structure search.
    pub services: Arc<crate::plugin::host::HostServices>,
}

/// The result: running slots, and the plugins that failed to start.
pub struct Loaded {
    /// The slots, in plugin-ID order, without any that failed or depend on one.
    pub slots: Vec<PluginSlot>,
    /// Plugins that did not start, with the reason.
    pub failed: Vec<(PluginId, String)>,
    /// How to register the contracts of each WebAssembly plugin again.
    pub(crate) providers: BTreeMap<PluginId, Provider>,
}

/// A started plugin, and how to register its contracts again if it is WebAssembly.
type Started = Result<(PluginSlot, Option<Provider>), String>;

/// Starts every enabled plugin. Plugins that can reach a common plugin start one after
/// another, in plugin-ID order, and the others at the same time
/// ([ADR-3239](../../../../../docs/adr/ADR-3239-plugins-start-side-by-side.md)). What they
/// log comes out in plugin-ID order. A plugin that fails to start is logged and dropped,
/// with every plugin that needs it.
pub fn load(
    graph: &Resolved,
    mut src: Sources<'_>,
    engine: &HostEngine,
    limits: PluginLimits,
    registry: &Arc<Registry>,
) -> Loaded {
    let components = components(graph, &src, engine);
    let waits = order::waits(graph, src.manifests);
    let mut slots = Vec::new();
    let mut failed: Vec<(PluginId, String)> = Vec::new();
    let mut providers = BTreeMap::new();
    let env = &Env {
        links: Links::default(),
        engine,
        limits,
        raised: src.raised,
        registry,
        worlds: &src.worlds,
        born: None,
        state_max: src.state_max,
        services: &src.services,
    };
    let (manifests, origins) = (src.manifests, src.origins);
    let threads = threads(src.threads);
    turns::run(
        &waits,
        threads,
        |i| {
            let manifest = graph
                .enabled
                .get(i)
                .and_then(|id| manifests.iter().find(|m| &m.id == id));
            let Some(m) = manifest else {
                return Work::Here(Box::new(|| None));
            };
            let span = tracing::info_span!("plugin.load", plugin.id = %m.id);
            match origins.get(&m.id) {
                Some(Origin::Wasm(n)) => {
                    let c = components.get(n).cloned();
                    Work::Apart(Box::new(move || Some(timed(&span, m, || wasm(env, c, m)))))
                }
                Some(Origin::Native) => {
                    let f = src.natives.remove(&m.id);
                    Work::Here(Box::new(move || {
                        Some(timed(&span, m, || native(f, m, registry)))
                    }))
                }
                None => Work::Here(Box::new(move || {
                    Some(timed(&span, m, || Err("no code was found".to_owned())))
                })),
            }
        },
        |i, done: Option<Option<(Started, Held)>>| {
            let Some(id) = graph.enabled.get(i) else {
                return;
            };
            let started = match done {
                Some(Some((started, lines))) => {
                    lines.write();
                    started
                }
                Some(None) => return,
                None => Err("the thread that started it stopped".to_owned()),
            };
            match started {
                Ok((slot, provider)) => {
                    providers.extend(provider.map(|p| (id.clone(), p)));
                    slots.push(slot);
                }
                Err(reason) => {
                    tracing::error!(
                        plugin.id = %id,
                        exception.message = %logs::cut(&reason),
                        "the plugin did not start"
                    );
                    failed.push((id.clone(), reason));
                }
            }
        },
    );
    drop_failed(graph, &failed, &mut slots, registry);
    Loaded {
        slots,
        failed,
        providers,
    }
}

/// `plugins.threads`, where 0 is as many as there are cores.
fn threads(configured: usize) -> usize {
    let cores = || std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    std::num::NonZero::new(configured).map_or_else(cores, std::num::NonZero::get)
}

fn drop_failed(
    graph: &Resolved,
    failed: &[(PluginId, String)],
    slots: &mut Vec<PluginSlot>,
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
                slots.remove(i).stop();
            }
        }
    }
}

fn wasm(
    env: &Env<'_>,
    component: Option<Result<Component, String>>,
    manifest: &Arc<Manifest>,
) -> Started {
    let component = component.ok_or_else(|| "its package is gone".to_owned())??;
    let started = crate::plugin::host::start::wasm(env, &component, manifest)?;
    Ok((started.slot, Some(started.provider)))
}

fn native(
    f: Option<Box<dyn NativePlugin>>,
    manifest: &Arc<Manifest>,
    registry: &Arc<Registry>,
) -> Started {
    let f = f.ok_or_else(|| "the native plugin was not given".to_owned())?;
    let ctx = NativeContext {
        plugin: manifest.id.clone(),
        registry: Arc::clone(registry),
    };
    let instance = f.start(&ctx)?;
    Ok((PluginSlot::new(Arc::clone(manifest), instance), None))
}
