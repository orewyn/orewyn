//! Host calls that carry bytes, with static types: the counterpart of
//! [`byte_calls`](crate::plugin::host::byte_calls) for the calls that a plugin makes to the host.
//!
//! With dynamic values every byte of a `list<u8>` is one [`Val`](wasmtime::component::Val), which
//! costs more than most of the answers
//! ([ADR 0161](../../docs/adr/0161-contract-calls-with-bytes-are-typed.md)).

use std::sync::Arc;

use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Handle, Value};
use wasmtime::StoreContextMut;
use wasmtime::component::LinkerInstance;

use crate::plugin::host::bindings::host::types::handles::WorldHandle;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api;

type Bytes = (Result<Vec<u8>, String>,);
type Unit = (Result<(), String>,);

/// Defines a function of the host whose shape carries bytes. `None`: it has another shape.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    contract: &str,
    function: &str,
    worlds: &Arc<Worlds>,
) -> Option<wasmtime::Result<()>> {
    if (contract, function) == ("host:rays/query", "trace") {
        // A plugin imports the call: from the next tick there is something to hit.
        worlds.want_targets();
    }
    if matches!(
        (contract, function),
        ("host:data/read", "any-entity") | ("host:data/write", "set-any-entity")
    ) {
        worlds.want_named_entities();
    }
    let (worlds, c, f) = (Arc::clone(worlds), contract.to_owned(), function.to_owned());
    let ask = move |cx: &StoreContextMut<'_, Ctx>, args: &[Value]| {
        host_api::checked(&worlds, cx.data(), &c, &f, args)
    };
    Some(match (contract, function) {
        ("host:blocks/read", "blocks" | "biomes" | "collide" | "light" | "block-entities")
        | ("host:rays/query", "trace") => {
            def.func_wrap(function, move |cx, (w, b): (WorldHandle, Vec<u8>)| {
                Ok(bytes(ask(&cx, &[handle(w), Value::Bytes(b)])))
            })
        }
        ("host:blocks/read", "height") => def.func_wrap(
            function,
            move |cx, (w, kind, b): (WorldHandle, u8, Vec<u8>)| {
                Ok(bytes(ask(
                    &cx,
                    &[handle(w), Value::U8(kind), Value::Bytes(b)],
                )))
            },
        ),
        ("host:blocks/write", "set") => def.func_wrap(
            function,
            move |cx, (w, b, updates): (WorldHandle, Vec<u8>, bool)| {
                let args = [handle(w), Value::Bytes(b), Value::Bool(updates)];
                Ok::<Unit, _>((ask(&cx, &args).map(|_| ()).map_err(|e| e.to_string()),))
            },
        ),
        ("host:blocks/write", "set-block-entities") => {
            def.func_wrap(function, move |cx, (w, b): (WorldHandle, Vec<u8>)| {
                let args = [handle(w), Value::Bytes(b)];
                Ok::<Unit, _>((ask(&cx, &args).map(|_| ()).map_err(|e| e.to_string()),))
            })
        }
        ("host:paths/query", "find") | ("host:sensors/query", "sense") => {
            def.func_wrap(function, move |cx, (w, b): (WorldHandle, Vec<u8>)| {
                let args = [handle(w), Value::Bytes(b)];
                Ok::<(Result<u64, String>,), _>((match ask(&cx, &args) {
                    Ok(Value::U64(ticket)) => Ok(ticket),
                    Ok(other) => Err(format!("the host answered {other:?}")),
                    Err(e) => Err(e.to_string()),
                },))
            })
        }
        ("host:http/serve", "respond") => {
            def.func_wrap(function, move |cx, (request, b): (u64, Vec<u8>)| {
                let args = [Value::U64(request), Value::Bytes(b)];
                Ok::<Unit, _>((ask(&cx, &args).map(|_| ()).map_err(|e| e.to_string()),))
            })
        }
        _ => return None,
    })
}

const fn handle(h: WorldHandle) -> Value {
    Value::Handle(Handle {
        slot: h.slot,
        generation: h.generation,
    })
}

fn bytes(answer: Result<Value, ContractError>) -> Bytes {
    (match answer {
        Ok(Value::Bytes(b)) => Ok(b),
        Ok(other) => Err(format!("the host answered {other:?}")),
        Err(e) => Err(e.to_string()),
    },)
}
