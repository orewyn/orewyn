//! Links a component's imports. The host defines no import by name: it
//! reads what the component asks for and allows only what the manifest
//! declares and the admin approved.

use std::sync::Arc;

use loam_contracts::generated::CONTRACTS;
use loam_contracts::{ContractError, Registry};
use loam_kernel::Worlds;
use loam_plugin::Manifest;
use wasmtime::Engine;
use wasmtime::component::types::ComponentItem;
use wasmtime::component::{Component, Linker, Val};

use crate::ctx::Ctx;
use crate::host_api::{self, HOST_CONTRACTS};
use crate::val::{result_val, to_value};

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
            } else if HOST_CONTRACTS.iter().any(|(c, _)| *c == contract) {
                let (worlds, c, fname) = (Arc::clone(worlds), contract.to_owned(), f.clone());
                def.func_new(&f, move |cx, _, p, r| {
                    if cx.data().deciding && !host_api::read_only(&c, &fname) {
                        r[0] = result_val(Err(read_only_error(&c, &fname)));
                        return Ok(());
                    }
                    let args = p
                        .iter()
                        .map(to_value)
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(ContractError::BadCall);
                    r[0] =
                        result_val(args.and_then(|a| {
                            host_api::call(&worlds, &cx.data().caller, &c, &fname, &a)
                        }));
                    Ok(())
                })
            } else {
                let (reg, c, fname) = (Arc::clone(registry), contract.to_owned(), f.clone());
                def.func_new(&f, move |cx, _, p, r| {
                    let deciding = cx.data().deciding;
                    r[0] = result_val(if deciding && !is_read_only(&c, &fname) {
                        Err(read_only_error(&c, &fname))
                    } else {
                        call(&reg, &c, &fname, p)
                    });
                    Ok(())
                })
            };
            result.map_err(|e| format!("linking `{name}`: {e}"))?;
        }
    }
    Ok(linker)
}

fn is_read_only(contract: &str, function: &str) -> bool {
    loam_plugin::read_only_calls()
        .iter()
        .any(|(c, f)| c == contract && f == function)
}

fn read_only_error(contract: &str, function: &str) -> ContractError {
    ContractError::Failed(format!(
        "{contract}.{function} is not read-only; a decide handler cannot call it"
    ))
}

fn allow(manifest: &Manifest, contract: &str, version: &str, import: &str) -> Result<(), String> {
    let known = CONTRACTS.iter().find(|c| c.id == contract);
    let Some(known) = known else {
        return Err(format!(
            "it imports `{import}`, which the host does not offer"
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

fn call(
    reg: &Registry,
    contract: &str,
    function: &str,
    params: &[Val],
) -> Result<loam_contracts::Value, ContractError> {
    let args = params
        .iter()
        .map(to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(ContractError::BadCall)?;
    reg.dynamic(contract)
        .ok_or_else(|| ContractError::Unavailable(contract.to_owned()))?
        .call(function, args)
}

fn log(plugin: &str, params: &[Val], results: &mut [Val]) {
    let (Some(Val::U8(level)), Some(Val::String(msg))) = (params.first(), params.get(1)) else {
        results[0] = Val::Result(Err(Some(Box::new(Val::String("bad log call".into())))));
        return;
    };
    crate::logs::line(plugin, *level, msg);
    results[0] = Val::Result(Ok(None));
}
