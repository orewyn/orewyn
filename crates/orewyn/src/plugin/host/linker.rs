//! Links a component's imports. The host defines no import by name: it
//! reads what the component asks for and allows only what the manifest
//! declares and the admin approved.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::kernel::Worlds;
use crate::plugin::Manifest;
use crate::plugin::contracts::{ContractError, Registry, Value};
use wasmtime::component::types::{ComponentFunc, ComponentItem};
use wasmtime::component::{Component, Linker, LinkerInstance, Val};
use wasmtime::{AsContextMut, Engine, StoreContextMut};

use crate::plugin::host::allow::allow;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{self, HOST_CONTRACTS};
use crate::plugin::host::services::HostServices;
use crate::plugin::host::typed;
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
        let funcs: Vec<(&str, ComponentFunc)> = inst
            .exports(engine)
            .filter_map(|(n, i)| match i.ty {
                ComponentItem::ComponentFunc(ty) => Some((n, ty)),
                _ => None,
            })
            .collect();
        if funcs.is_empty() {
            continue; // types only
        }
        let (contract, version) = name.split_once('@').unwrap_or((name, ""));
        allow(manifest, contract, version, name)?;
        let mut def = linker
            .instance(name)
            .map_err(|e| format!("linking `{name}`: {e}"))?;
        for (f, ty) in funcs {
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
            } else if contract == host_api::CLUSTER {
                crate::plugin::host::host_cluster::link(&mut def, &f, services, worlds)
            } else if contract == host_api::PROFILES {
                crate::plugin::host::host_profiles::link(&mut def, &f, services, worlds)
            } else if contract == host_api::HTTP_SEND {
                crate::plugin::host::host_fetch::link(&mut def, &f, services, worlds)
            } else if HOST_CONTRACTS.iter().any(|(c, _)| *c == contract) {
                link_host(&mut def, contract, &f, &ty, worlds)
            } else {
                link_contract(&mut def, contract, &f, &ty, registry, worlds)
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

/// Defines a function of a host contract: with static types when its signature has them, else
/// with dynamic values.
fn link_host(
    def: &mut LinkerInstance<'_, Ctx>,
    contract: &str,
    function: &str,
    ty: &ComponentFunc,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    // A plugin imports the call: from the next tick there is something to hit.
    if (contract, function) == ("host:rays/query", "trace") {
        worlds.want_targets();
    }
    if matches!(
        (contract, function),
        ("host:data/read", "any-entity") | ("host:data/write", "set-any-entity")
    ) {
        worlds.want_named_entities();
    }
    let (worlds, c, f) = (Arc::clone(worlds), contract.to_owned(), function.to_owned());
    let answer = move |cx: StoreContextMut<'_, Ctx>, args: &[Value]| {
        host_api::checked(&worlds, cx.data(), &c, &f, args)
    };
    if let Some(linked) = typed::link(def, function, ty, answer.clone()) {
        return linked;
    }
    def.func_new(function, move |mut cx, _, p, r| {
        r[0] = result_val(values(p).and_then(|a| answer(cx.as_context_mut(), &a)));
        Ok(())
    })
}

/// Defines a function of a plugin's contract, which its provider answers.
fn link_contract(
    def: &mut LinkerInstance<'_, Ctx>,
    contract: &str,
    function: &str,
    ty: &ComponentFunc,
    registry: &Arc<Registry>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let read_only = is_read_only(contract, function);
    let (reg, c, f) = (
        Arc::clone(registry),
        contract.to_owned(),
        function.to_owned(),
    );
    let worlds = Arc::clone(worlds);
    let answer = move |mut cx: StoreContextMut<'_, Ctx>, args: &[Value]| {
        if cx.data().deciding && !read_only {
            return Err(host_api::read_only_error(&c, &f));
        }
        call(&reg, &worlds, &mut cx, &c, &f, args)
    };
    if let Some(linked) = typed::link(def, function, ty, answer.clone()) {
        return linked;
    }
    def.func_new(function, move |mut cx, _, p, r| {
        r[0] = result_val(values(p).and_then(|a| answer(cx.as_context_mut(), &a)));
        Ok(())
    })
}

/// The arguments of a call with dynamic values.
fn values(params: &[Val]) -> Result<Vec<Value>, ContractError> {
    params
        .iter()
        .map(to_value)
        .collect::<Result<_, _>>()
        .map_err(ContractError::BadCall)
}

fn is_read_only(contract: &str, function: &str) -> bool {
    crate::plugin::read_only_calls()
        .iter()
        .any(|(c, f)| c == contract && f == function)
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
    cx: &mut StoreContextMut<'_, Ctx>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    host_api::outside_region(worlds, &cx.data().caller, args)?;
    let provider = reg
        .dynamic(contract)
        .ok_or_else(|| ContractError::Unavailable(contract.to_owned()))?;
    let queued = cx.data().caller.region != 0 && !provider.at_region_scope();
    if !queued {
        return provider.call(function, args.to_vec());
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
    let result = provider.call(function, args.to_vec());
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
