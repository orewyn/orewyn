//! Links a component's imports. The host defines no import by name: it
//! reads what the component asks for and allows only what the manifest
//! declares, the admin approved and the contract has.

use std::sync::Arc;

use crate::kernel::Worlds;
use crate::plugin::Manifest;
use crate::plugin::contracts::Registry;
use wasmtime::Engine;
use wasmtime::component::types::{ComponentFunc, ComponentInstance, ComponentItem};
use wasmtime::component::{Component, Linker, LinkerInstance, Val};

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{self, HOST_CONTRACTS};
use crate::plugin::host::host_data_packs::{self, PackFiles};
use crate::plugin::host::host_pack_manage;
use crate::plugin::host::host_saved_structures::{self, Saves};
use crate::plugin::host::host_telemetry;
use crate::plugin::host::host_vanilla::{self, VanillaFiles};
use crate::plugin::host::send;
use crate::plugin::host::services::HostServices;
use crate::plugin::host::val::answer;

mod check;
mod imports;
mod shared;

pub(crate) use shared::Links;

/// The contract of the log import.
const LOG: &str = "host:log/log";

/// Builds the linker of a component whose imports the manifest allows. It asks `manifest` for
/// the queue of the database only, so it serves every plugin of a component that does not
/// import that.
///
/// # Errors
///
/// A reason that names the import that did not link.
pub(crate) fn build(
    engine: &Engine,
    component: &Component,
    manifest: &Manifest,
    registry: &Arc<Registry>,
    worlds: &Arc<Worlds>,
    services: &Arc<HostServices>,
) -> Result<Linker<Ctx>, String> {
    let mut linker: Linker<Ctx> = Linker::new(engine);
    for (name, item) in component.component_type().imports(engine) {
        let ComponentItem::ComponentInstance(inst) = item.ty else {
            return Err(format!("it imports `{name}`, which is not an interface"));
        };
        let funcs: Vec<(&str, ComponentFunc)> = functions(engine, &inst).collect();
        if funcs.is_empty() {
            continue; // types only
        }
        let contract = name.split_once('@').map_or(name, |(c, _)| c);
        if contract == send::SEND {
            send::link_kernel(&mut linker, name, &funcs, worlds)?;
            continue;
        }
        let mut def = linker
            .instance(name)
            .map_err(|e| format!("linking `{name}`: {e}"))?;
        for (f, ty) in funcs {
            let f = f.to_owned();
            let worldless = link_worldless(&mut def, contract, &f, &ty, &Files::of(services));
            let result = if let Some(linked) = worldless {
                linked
            } else if contract == host_api::DATABASE {
                let queue = services.database.queue(manifest)?;
                crate::plugin::host::host_database::link(&mut def, &f, queue, services, worlds)
            } else if let Some(linked) = link_service(&mut def, contract, &f, services, worlds) {
                linked
            } else if HOST_CONTRACTS.iter().any(|(c, _)| *c == contract) {
                imports::link_host(&mut def, contract, &f, &ty, worlds)
            } else {
                imports::link_contract(&mut def, contract, &f, &ty, registry)
            };
            result.map_err(|e| format!("linking `{name}`: {e}"))?;
        }
    }
    Ok(linker)
}

/// Defines the imports that a service of the instance answers. `None`: not one of them.
fn link_service(
    def: &mut LinkerInstance<'_, Ctx>,
    contract: &str,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> Option<wasmtime::Result<()>> {
    use crate::plugin::host::{host_cache, host_cluster, host_fetch, host_images};
    use crate::plugin::host::{host_instance, host_jobs, host_profiles, host_structures};
    Some(match contract {
        _ if host_instance::answers(contract, function, services) => {
            host_instance::link(def, function, services, worlds)
        }
        _ if host_structures::answers(contract, function) => {
            host_structures::link(def, function, services, worlds)
        }
        host_api::IMAGES => host_images::link(def, function, services, worlds),
        crate::plugin::host_contracts::CACHE => host_cache::link(def, function),
        host_api::JOBS => host_jobs::link(def, function, services, worlds),
        host_api::DATA_PACKS_MANAGE => {
            host_pack_manage::link(def, function, &services.reload, worlds)
        }
        host_api::CLUSTER => host_cluster::link(def, function, services, worlds),
        host_api::PROFILES => host_profiles::link(def, function, services, worlds),
        host_api::HTTP_SEND => host_fetch::link(def, function, services, worlds),
        _ => return None,
    })
}

/// The functions of an interface, without its types.
fn functions<'a>(
    engine: &'a Engine,
    interface: &'a ComponentInstance,
) -> impl Iterator<Item = (&'a str, ComponentFunc)> {
    interface
        .exports(engine)
        .filter_map(|(name, item)| match item.ty {
            ComponentItem::ComponentFunc(ty) => Some((name, ty)),
            _ => None,
        })
}

/// The files that a plugin reads with no world.
#[derive(Clone)]
pub(crate) struct Files {
    vanilla: Arc<VanillaFiles>,
    data_packs: Arc<PackFiles>,
    saved: Saves,
}

impl Files {
    pub(crate) fn of(services: &HostServices) -> Self {
        Self {
            vanilla: Arc::clone(&services.vanilla),
            data_packs: Arc::clone(&services.data_packs),
            saved: services.saved_structures.clone(),
        }
    }
}

/// Defines the imports that need no world, which a job has too. `None`: not one of them.
fn link_worldless(
    def: &mut LinkerInstance<'_, Ctx>,
    contract: &str,
    function: &str,
    ty: &ComponentFunc,
    files: &Files,
) -> Option<wasmtime::Result<()>> {
    Some(match contract {
        LOG => def.func_new(function, |cx, _, p, r| {
            log(&cx.data().caller.plugin, p, r);
            Ok(())
        }),
        host_api::TELEMETRY => host_telemetry::link(def, function, ty),
        crate::plugin::host_contracts::CACHE => {
            crate::plugin::host::host_cache::link(def, function)
        }
        host_api::VANILLA_DATA => host_vanilla::link(def, function, &files.vanilla),
        host_api::DATA_PACKS => host_data_packs::link(def, function, &files.data_packs),
        host_api::SAVED_STRUCTURES => host_saved_structures::link(def, function, &files.saved),
        _ => return None,
    })
}

/// The imports of a job: those that need no world, and a trap for everything else, so that a job
/// sees no world and changes nothing
/// ([ADR-0355](../../../docs/adr/ADR-0355-jobs-run-plugin-code-beside-the-tick.md)).
///
/// # Errors
///
/// When Wasmtime refuses a definition.
pub(crate) fn build_job(
    engine: &Engine,
    component: &Component,
    files: &Files,
) -> wasmtime::Result<Linker<Ctx>> {
    let mut linker: Linker<Ctx> = Linker::new(engine);
    for (name, item) in component.component_type().imports(engine) {
        let ComponentItem::ComponentInstance(inst) = &item.ty else {
            continue;
        };
        let contract = name.split_once('@').map_or(name, |(c, _)| c);
        if contract == send::SEND {
            let mut def = linker.instance(name)?;
            for (function, _) in functions(engine, inst) {
                send::link(&mut def, function, send::To::Job)?;
            }
            continue;
        }
        if ![
            LOG,
            host_api::TELEMETRY,
            crate::plugin::host_contracts::CACHE,
            host_api::VANILLA_DATA,
            host_api::DATA_PACKS,
            host_api::SAVED_STRUCTURES,
        ]
        .contains(&contract)
        {
            continue;
        }
        let mut def = linker.instance(name)?;
        for (function, ty) in functions(engine, inst) {
            if let Some(linked) = link_worldless(&mut def, contract, function, &ty, files) {
                linked?;
            }
        }
    }
    linker.define_unknown_imports_as_traps(component)?;
    Ok(linker)
}

fn log(plugin: &str, params: &[Val], results: &mut [Val]) {
    let (Some(Val::U8(level)), Some(Val::String(msg))) = (params.first(), params.get(1)) else {
        let why = Val::String("bad log call".into());
        answer(results, Val::Result(Err(Some(Box::new(why)))));
        return;
    };
    crate::plugin::logs::line(plugin, *level, msg);
    answer(results, Val::Result(Ok(None)));
}

#[cfg(test)]
mod tests;
