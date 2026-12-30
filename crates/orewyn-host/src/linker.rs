//! Links a component's imports. The host defines no import by name: it
//! reads what the component asks for and allows only what the manifest
//! declares, the admin approved and the contract has.

use std::sync::Arc;

use crate::kernel::Worlds;
use crate::plugin::Manifest;
use crate::plugin::contracts::Registry;
use wasmtime::Engine;
use wasmtime::component::types::{ComponentFunc, ComponentInstance, ComponentItem};
use wasmtime::component::{Component, Linker, LinkerInstance, Type, Val};

use crate::plugin::host::allow::allow;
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

mod imports;

/// The contract of the log import.
const LOG: &str = "host:log/log";

/// Builds the linker for one plugin.
///
/// # Errors
///
/// A reason that names the import that the plugin may not use.
pub fn build(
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
        if send::needs_no_permission(&mut linker, name, &funcs, worlds)? {
            continue;
        }
        let (contract, version) = name.split_once('@').unwrap_or((name, ""));
        let names: Vec<&str> = funcs.iter().map(|(n, _)| *n).collect();
        allow(manifest, contract, version, name, &names)?;
        let mut def = linker
            .instance(name)
            .map_err(|e| format!("linking `{name}`: {e}"))?;
        for (f, ty) in funcs {
            returns_result(&ty).map_err(|why| format!("it imports `{f}` of `{name}` {why}"))?;
            let f = f.to_owned();
            let worldless = link_worldless(
                &mut def,
                contract,
                &f,
                &ty,
                &manifest.id.to_string(),
                &Files::of(services),
            );
            let result = if let Some(linked) = worldless {
                linked
            } else if contract == host_api::DATABASE {
                let queue = services.database.queue(manifest)?;
                crate::plugin::host::host_database::link(&mut def, &f, queue, services, worlds)
            } else if crate::plugin::host::host_instance::answers(contract, &f, services) {
                crate::plugin::host::host_instance::link(&mut def, &f, services, worlds)
            } else if crate::plugin::host::host_structures::answers(contract, &f) {
                crate::plugin::host::host_structures::link(&mut def, &f, services, worlds)
            } else if contract == host_api::IMAGES {
                crate::plugin::host::host_images::link(&mut def, &f, services, worlds)
            } else if contract == crate::plugin::host_contracts::CACHE {
                crate::plugin::host::host_cache::link(&mut def, &f)
            } else if contract == host_api::JOBS {
                crate::plugin::host::host_jobs::link(&mut def, &f, services, worlds)
            } else if contract == host_api::DATA_PACKS_MANAGE {
                host_pack_manage::link(&mut def, &f, &services.reload, worlds)
            } else if contract == host_api::CLUSTER {
                crate::plugin::host::host_cluster::link(&mut def, &f, services, worlds)
            } else if contract == host_api::PROFILES {
                crate::plugin::host::host_profiles::link(&mut def, &f, services, worlds)
            } else if contract == host_api::HTTP_SEND {
                crate::plugin::host::host_fetch::link(&mut def, &f, services, worlds)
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

/// Refuses an import that does not answer with the one `result` of every contract
/// function (CWE-248): the host function would have nowhere to put its answer.
fn returns_result(ty: &ComponentFunc) -> Result<(), &'static str> {
    let mut results = ty.results();
    match (results.next(), results.next()) {
        (Some(Type::Result(_)), None) => Ok(()),
        _ => Err("with a signature that is not the contract's: it must return one `result`"),
    }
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
    plugin: &str,
    files: &Files,
) -> Option<wasmtime::Result<()>> {
    Some(match contract {
        LOG => {
            let plugin = plugin.to_owned();
            def.func_new(function, move |_, _, p, r| {
                log(&plugin, p, r);
                Ok(())
            })
        }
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
    plugin: &str,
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
            if let Some(linked) = link_worldless(&mut def, contract, function, &ty, plugin, files) {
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
