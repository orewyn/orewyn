//! The imports that the host or another plugin answers: a host contract's functions and a
//! plugin contract's, each with static types when its signature has them.

use std::sync::Arc;

use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Registry, Value};
use wasmtime::StoreContextMut;
use wasmtime::component::LinkerInstance;
use wasmtime::component::types::ComponentFunc;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api;
use crate::plugin::host::typed;
use crate::plugin::host::val::link_dynamic;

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
    // A schedule counts from the tick that the plugin read, so it needs the ticks too.
    if matches!(
        (contract, function),
        ("host:blocks/read", "ticks") | ("host:blocks/write", "schedule-ticks")
    ) {
        worlds.want_ticks();
    }
    if contract == "host:entities/read" {
        worlds.want(function);
    }
    if matches!(
        (contract, function),
        ("host:data/read", "any-entity") | ("host:data/write", "set-any-entity")
    ) {
        worlds.want_named_entities();
    }
    if (contract, function) == ("host:entities/any", "tags") {
        worlds.want_chunked_tags();
    }
    if (contract, function) == ("host:entities/any", "eye-height") {
        worlds.want_eye_heights();
    }
    if matches!(
        (contract, function),
        (
            "host:entities/any",
            "attribute" | "attribute-modifiers" | "attribute-value"
        ) | ("host:players/state", "attribute-value")
    ) {
        worlds.want_named_attributes();
    }
    if (contract, function) == ("host:entities/any", "riding") {
        worlds.want_seatings();
    }
    if contract == "host:progress/read" {
        worlds.want_progress();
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
    link_dynamic(def, function, ask)
}

/// Defines a function of a plugin's contract, which its provider answers.
pub(super) fn link_contract(
    def: &mut LinkerInstance<'_, Ctx>,
    contract: &str,
    function: &str,
    ty: &ComponentFunc,
    registry: &Arc<Registry>,
) -> wasmtime::Result<()> {
    let read_only = is_read_only(contract, function);
    let (reg, c, f) = (
        Arc::clone(registry),
        contract.to_owned(),
        function.to_owned(),
    );
    let ask = move |cx: StoreContextMut<'_, Ctx>, args: &[Value]| {
        if cx.data().deciding && !read_only {
            return Err(host_api::read_only_error(&c, &f));
        }
        call(&reg, &c, &f, args)
    };
    if let Some(linked) = typed::link(def, function, ty, ask.clone()) {
        return linked;
    }
    link_dynamic(def, function, ask)
}

fn is_read_only(contract: &str, function: &str) -> bool {
    crate::plugin::read_only_calls()
        .iter()
        .any(|(c, f)| c == contract && f == function)
}

/// A call from a plugin to the provider of a contract.
fn call(
    reg: &Registry,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    reg.dynamic(contract)
        .ok_or_else(|| ContractError::Unavailable(contract.to_owned()))?
        .call(function, args.to_vec())
}
