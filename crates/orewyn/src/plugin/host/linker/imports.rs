//! The imports that the host or another plugin answers: a host contract's functions and a
//! plugin contract's, each with static types when its signature has them.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Registry, Value};
use wasmtime::component::types::ComponentFunc;
use wasmtime::component::{LinkerInstance, Val};
use wasmtime::{AsContextMut, StoreContextMut};

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api;
use crate::plugin::host::typed;
use crate::plugin::host::val::{answer, result_val, to_value};

/// Defines a function of a host contract: with static types when its signature has them, else
/// with dynamic values.
pub(super) fn link_host(
    def: &mut LinkerInstance<'_, Ctx>,
    contract: &str,
    function: &str,
    ty: &ComponentFunc,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    if contract == host_api::LEVEL {
        return crate::plugin::host::host_level::link(def, function);
    }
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
    if let Some(linked) = crate::plugin::host::numbers::link(def, contract, function, worlds) {
        return linked;
    }
    let (worlds, c, f) = (Arc::clone(worlds), contract.to_owned(), function.to_owned());
    let ask = move |cx: StoreContextMut<'_, Ctx>, args: &[Value]| {
        host_api::checked(&worlds, cx.data(), &c, &f, args)
    };
    if let Some(linked) = typed::link(def, function, ty, ask.clone()) {
        return linked;
    }
    def.func_new(function, move |mut cx, _, p, r| {
        let answered = values(p).and_then(|a| ask(cx.as_context_mut(), &a));
        answer(r, result_val(answered));
        Ok(())
    })
}

/// Defines a function of a plugin's contract, which its provider answers.
pub(super) fn link_contract(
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
    let ask = move |mut cx: StoreContextMut<'_, Ctx>, args: &[Value]| {
        if cx.data().deciding && !read_only {
            return Err(host_api::read_only_error(&c, &f));
        }
        call(&reg, &worlds, &mut cx, &c, &f, args)
    };
    if let Some(linked) = typed::link(def, function, ty, ask.clone()) {
        return linked;
    }
    def.func_new(function, move |mut cx, _, p, r| {
        let answered = values(p).and_then(|a| ask(cx.as_context_mut(), &a));
        answer(r, result_val(answered));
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
            plugin.id = %data.caller.plugin,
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
