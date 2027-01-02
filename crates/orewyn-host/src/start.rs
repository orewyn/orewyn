//! Starts one WebAssembly plugin: its one copy, and its contracts.

use crate::plugin::host::shared_cache::SharedCache;
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::config::PluginLimits;
use crate::kernel::{PluginSlot, Worlds};
use crate::plugin::Manifest;
use crate::plugin::contracts::Registry;
use crate::plugin::host::traps::Traps;
use crate::plugin::logs::in_turn;
use wasmtime::component::Component;

use crate::plugin::host::cell::Cell;
use crate::plugin::host::copy::Shared;
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::linker;
use crate::plugin::host::wasm_plugin::WasmPlugin;

mod provide;

pub(crate) use provide::Provider;
use provide::provide_all;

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
    let claims = |station: bool| {
        let mut hooks = manifest.blocks.values().flatten();
        // The weather ticks and the minecarts are functions of the block behaviour.
        hooks.any(|h| h.station() == station)
            || (!station && (manifest.weather_ticks || manifest.minecarts))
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
            "it claims blocks, weather ticks or minecarts but exports no {name}"
        )),
        None => Ok(()),
    }
}

/// A started WebAssembly plugin and the handle to register its contracts.
pub(crate) struct Wasm {
    pub(crate) slot: PluginSlot,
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
    /// For plugins that a reload adds: the view that `start` reads, which has their folders.
    pub(crate) born: Option<&'a Arc<Worlds>>,
    pub(crate) state_max: usize,
    pub(crate) services: &'a Arc<crate::plugin::host::HostServices>,
    /// The linked components, which all plugins of a package share.
    pub(crate) links: linker::Links,
}

/// Links the component for one plugin ID: the code that every copy shares.
pub(crate) fn code(
    env: &Env<'_>,
    component: &Component,
    manifest: &Arc<Manifest>,
    traps: Arc<Traps>,
) -> Result<Arc<Shared>, String> {
    let engine = env.engine.engine();
    let pre = env.links.of(engine, component, manifest, || {
        linker::build(
            engine,
            component,
            manifest,
            env.registry,
            env.worlds,
            env.services,
        )?
        .instantiate_pre(component)
        .map_err(|e| format!("instantiating: {e}"))
    })?;
    if !has_state(env.engine, component) {
        let plugin = manifest.id.clone();
        in_turn(move || {
            tracing::info!(
                plugin.id = %plugin,
                "the plugin has no state hooks (orewyn:lifecycle/state): it loses its memory state at a reload and after a trap"
            );
        });
    }
    Ok(Arc::new(Shared {
        engine: env.engine.engine().clone(),
        commit: env.services.commit,
        component: component.clone(),
        pre,
        manifest: Arc::clone(manifest),
        limits: limits_of(env, manifest),
        telemetry: Arc::clone(&env.services.telemetry),
        clock: env.engine.clock(),
        time: env.engine.time.clone(),
        cache: Arc::new(SharedCache::new(env.limits.shared_cache_mib)),
        state_max: env.state_max,
        traps,
        ticks: AtomicBool::default(),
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
    let (plugin, ms) = (manifest.id.clone(), raised.hard_deadline.as_millis());
    let mib = raised.memory_mib;
    if env.raised.contains(&plugin.to_string()) {
        in_turn(move || {
            tracing::info!(
                plugin.id = %plugin,
                "the plugin has raised limits: {ms} ms and {mib} MiB for each call"
            );
        });
        return raised;
    }
    in_turn(move || {
        tracing::warn!(plugin.id = %plugin, "the plugin asks for {ms} ms and {mib} MiB for each call and keeps the instance's limits; \
             set `raise-limits = true` in its `[plugins]` table to allow it");
    });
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
    manifest: &Arc<Manifest>,
) -> Result<Wasm, String> {
    check_claims(env.engine, component, manifest)?;
    let traps = Arc::new(Traps::default());
    let shared = code(env, component, manifest, Arc::clone(&traps))?;
    let cell = Arc::new(Mutex::new(Cell::new(shared, Arc::clone(&traps), env.born)?));
    let provider = Provider {
        cell: Arc::clone(&cell),
        traps: Arc::clone(&traps),
    };
    provide_all(manifest, env.registry, &provider)?;
    let slot = PluginSlot::new(Arc::clone(manifest), Box::new(WasmPlugin { cell, traps }));
    Ok(Wasm { slot, provider })
}
