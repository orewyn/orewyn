//! Links a component's imports. The host defines no import by name: it
//! reads what the component asks for and allows only what the manifest
//! declares and the admin approved.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::kernel::Worlds;
use crate::plugin::Manifest;
use crate::plugin::contracts::generated::CONTRACTS;
use crate::plugin::contracts::{ContractError, Registry};
use wasmtime::Engine;
use wasmtime::component::types::ComponentItem;
use wasmtime::component::{Component, Linker, LinkerInstance, Val};

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{self, HOST_CONTRACTS};
use crate::plugin::host::services::HostServices;
use crate::plugin::host::val::{result_val, to_value};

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
        let funcs: Vec<&str> = inst
            .exports(engine)
            .filter(|(_, i)| matches!(i.ty, ComponentItem::ComponentFunc(_)))
            .map(|(n, _)| n)
            .collect();
        if funcs.is_empty() {
            continue; // types only
        }
        let (contract, version) = name.split_once('@').unwrap_or((name, ""));
        allow(manifest, contract, version, name)?;
        let mut def = linker
            .instance(name)
            .map_err(|e| format!("linking `{name}`: {e}"))?;
        for f in funcs {
            let f = f.to_owned();
            let result = if contract == LOG {
                let plugin = manifest.id.to_string();
                def.func_new(&f.clone(), move |_, _, p, r| {
                    log(&plugin, p, r);
                    Ok(())
                })
            } else if contract == host_api::DATABASE {
                let queue = services.database.queue(manifest)?;
                crate::plugin::host::host_database::link(&mut def, &f, queue, services, worlds)
            } else if contract == host_api::INSTANCE {
                crate::plugin::host::host_instance::link(&mut def, &f, services)
            } else if contract == host_api::STRUCTURES {
                crate::plugin::host::host_structures::link(&mut def, &f, services, worlds)
            } else if contract == host_api::IMAGES {
                crate::plugin::host::host_images::link(&mut def, &f, services, worlds)
            } else if contract == host_api::JOBS {
                crate::plugin::host::host_jobs::link(&mut def, &f, services, worlds)
            } else if contract == host_api::PROFILES {
                crate::plugin::host::host_profiles::link(&mut def, &f, services, worlds)
            } else if contract == host_api::HTTP_SEND {
                crate::plugin::host::host_fetch::link(&mut def, &f, services, worlds)
            } else if HOST_CONTRACTS.iter().any(|(c, _)| *c == contract) {
                crate::plugin::host::host_bytes::link(&mut def, contract, &f, worlds)
                    .unwrap_or_else(|| link_host(&mut def, contract, &f, worlds))
            } else {
                let (reg, c, fname) = (Arc::clone(registry), contract.to_owned(), f.clone());
                let worlds = Arc::clone(worlds);
                def.func_new(&f, move |mut cx, _, p, r| {
                    let deciding = cx.data().deciding;
                    r[0] = result_val(if deciding && !is_read_only(&c, &fname) {
                        Err(host_api::read_only_error(&c, &fname))
                    } else {
                        call(&reg, &worlds, &mut cx, &c, &fname, p)
                    });
                    Ok(())
                })
            };
            result.map_err(|e| format!("linking `{name}`: {e}"))?;
        }
    }
    Ok(linker)
}

/// The imports of a job: the log, and a trap for everything else, so that a job sees no
/// world and changes nothing
/// ([ADR i0507](../../../docs/adr/i0507-jobs-run-plugin-code-beside-the-tick.md)).
///
/// # Errors
///
/// When Wasmtime refuses a definition.
pub(crate) fn build_job(
    engine: &Engine,
    component: &Component,
    plugin: &str,
) -> wasmtime::Result<Linker<Ctx>> {
    let mut linker: Linker<Ctx> = Linker::new(engine);
    for (name, _) in component.component_type().imports(engine) {
        if name.split_once('@').map(|(c, _)| c) != Some(LOG) {
            continue;
        }
        let plugin = plugin.to_owned();
        linker.instance(name)?.func_new("log", move |_, _, p, r| {
            log(&plugin, p, r);
            Ok(())
        })?;
    }
    linker.define_unknown_imports_as_traps(component)?;
    Ok(linker)
}

/// Defines a function of a host contract, with dynamic values.
fn link_host(
    def: &mut LinkerInstance<'_, Ctx>,
    contract: &str,
    function: &str,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (worlds, c, f) = (Arc::clone(worlds), contract.to_owned(), function.to_owned());
    def.func_new(function, move |cx, _, p, r| {
        let args = p
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(ContractError::BadCall);
        r[0] = result_val(args.and_then(|a| host_api::checked(&worlds, cx.data(), &c, &f, &a)));
        Ok(())
    })
}

fn is_read_only(contract: &str, function: &str) -> bool {
    crate::plugin::read_only_calls()
        .iter()
        .any(|(c, f)| c == contract && f == function)
}

fn allow(manifest: &Manifest, contract: &str, version: &str, import: &str) -> Result<(), String> {
    let known = CONTRACTS.iter().find(|c| c.id == contract);
    let Some(known) = known else {
        // A contract that another plugin defines: the manifest must name it,
        // and the dependency graph has checked that a plugin provides it.
        if manifest.requires.contains_key(contract) || manifest.optional.contains_key(contract) {
            return Ok(());
        }
        return Err(format!(
            "it imports `{import}`, which the host does not offer and the manifest neither requires nor lists as optional"
        ));
    };
    if !version.is_empty() && known.version != version {
        return Err(format!(
            "it imports `{import}` but the host has {contract}@{}",
            known.version
        ));
    }
    if let Some((_, permission)) = HOST_CONTRACTS.iter().find(|(c, _)| *c == contract) {
        if manifest.permissions.request.contains(*permission) {
            return Ok(());
        }
        return Err(format!(
            "it imports `{import}` but the manifest does not ask for the permission `{permission}`"
        ));
    }
    if manifest.requires.contains_key(contract) || manifest.optional.contains_key(contract) {
        return Ok(());
    }
    Err(format!(
        "it imports `{import}` but the manifest neither requires nor lists it as optional"
    ))
}

/// A call from a plugin copy to the provider of a contract.
///
/// A call from a region copy to a provider that is not at region scope is a
/// queued call: it counts as one round, and the time that the provider
/// takes does not count towards the caller's deadline
/// ([ADR 0068](../../../docs/adr/0068-queued-calls-run-in-the-documented-order.md)).
fn call(
    reg: &Registry,
    worlds: &Worlds,
    cx: &mut wasmtime::StoreContextMut<'_, Ctx>,
    contract: &str,
    function: &str,
    params: &[Val],
) -> Result<crate::plugin::contracts::Value, ContractError> {
    let args = params
        .iter()
        .map(to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(ContractError::BadCall)?;
    host_api::outside_region(worlds, &cx.data().caller, &args)?;
    let provider = reg
        .dynamic(contract)
        .ok_or_else(|| ContractError::Unavailable(contract.to_owned()))?;
    let queued = cx.data().caller.region != 0 && !provider.at_region_scope();
    if !queued {
        return provider.call(function, args);
    }
    let data = cx.data_mut();
    data.queued += 1;
    if data.queued > data.max_rounds {
        tracing::warn!(
            plugin = %data.caller.plugin,
            "a call made more than {} queued calls (`tick.max-call-rounds`); the rest return an error",
            data.max_rounds
        );
        return Err(ContractError::Failed(format!(
            "call-rounds: more than {} queued calls in one call",
            data.max_rounds
        )));
    }
    let before = data.ticks.load(Ordering::Relaxed);
    let result = provider.call(function, args);
    let data = cx.data_mut();
    let now = data.ticks.load(Ordering::Relaxed);
    // The caller was suspended while the provider ran.
    data.deadline_at += now.saturating_sub(before);
    let left = data.deadline_at.saturating_sub(now).max(1);
    cx.set_epoch_deadline(left);
    result
}

fn log(plugin: &str, params: &[Val], results: &mut [Val]) {
    let (Some(Val::U8(level)), Some(Val::String(msg))) = (params.first(), params.get(1)) else {
        results[0] = Val::Result(Err(Some(Box::new(Val::String("bad log call".into())))));
        return;
    };
    crate::plugin::logs::line(plugin, *level, msg);
    results[0] = Val::Result(Ok(None));
}
