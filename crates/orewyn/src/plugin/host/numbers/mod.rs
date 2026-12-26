//! The host functions that take or give numbers. They are linked with static types, so a call
//! formats and parses no text and allocates nothing for its numbers
//! ([ADR i1589](../../../../docs/adr/i1589-host-functions-take-numbers.md)).

mod display;
mod entities;
mod players;
mod rest;
mod worlds;

use std::sync::Arc;

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};
use wasmtime::component::{ComponentNamedList, ComponentType, Lift, LinkerInstance, Lower};

use crate::plugin::host::bindings::host::types::handles::WorldHandle;
use crate::plugin::host::ctx::{Caller, Ctx};
use crate::plugin::host::host_api;

/// A handle of either kind: the two are the same record.
pub(super) type Id = WorldHandle;

pub(super) fn handle(h: Id) -> Handle {
    Handle {
        slot: h.slot,
        generation: h.generation,
    }
}

pub(super) fn id(h: Handle) -> Id {
    Id {
        slot: h.slot,
        generation: h.generation,
    }
}

/// Who calls, and what the call may reach.
pub(super) struct Call<'a> {
    worlds: &'a Worlds,
    caller: &'a Caller,
}

impl<'a> Call<'a> {
    /// The worlds and the sender, when the handles of the call are in the caller's reach.
    /// Every function asks here first.
    pub(super) fn at<const N: usize>(
        &self,
        handles: [Id; N],
    ) -> Result<(&'a Worlds, Sender<'a>), ContractError> {
        let values = handles.map(|h| Value::Handle(handle(h)));
        host_api::outside_region(self.worlds, self.caller, &values)?;
        let by = Sender {
            plugin: &self.caller.plugin,
            world: self.caller.world.as_deref(),
            region: self.caller.region,
        };
        Ok((self.worlds, by))
    }
}

/// One import to define.
pub(super) struct Import<'a, 'l> {
    def: &'a mut LinkerInstance<'l, Ctx>,
    contract: &'a str,
    function: &'a str,
    worlds: &'a Arc<Worlds>,
}

impl Import<'_, '_> {
    /// Defines it with `body`, which decide may call only when the function reads.
    pub(super) fn answer<P, R>(
        self,
        body: impl Fn(&Call<'_>, P) -> Result<R, ContractError> + Send + Sync + 'static,
    ) -> wasmtime::Result<()>
    where
        P: ComponentNamedList + Lift + 'static,
        R: ComponentType + Lower + Send + Sync + 'static,
        (Result<R, String>,): ComponentNamedList + Lower,
    {
        let worlds = Arc::clone(self.worlds);
        let read = host_api::read_only(self.contract, self.function);
        let (contract, function) = (self.contract.to_owned(), self.function.to_owned());
        self.def.func_wrap(self.function, move |cx, params: P| {
            let data: &Ctx = cx.data();
            let answer = if data.deciding && !read {
                Err(host_api::read_only_error(&contract, &function))
            } else {
                let call = Call {
                    worlds: &worlds,
                    caller: &data.caller,
                };
                body(&call, params)
            };
            Ok((answer.map_err(|e| e.to_string()),))
        })
    }
}

/// Defines `function` when it is one of those that take or give numbers; `None` when it is not.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    contract: &str,
    function: &str,
    worlds: &Arc<Worlds>,
) -> Option<wasmtime::Result<()>> {
    let import = Import {
        def,
        contract,
        function,
        worlds,
    };
    match contract {
        "host:players/state" | "host:players/change" => players::body(import),
        "host:clients/read" | "host:clients/manage" => players::client(import),
        "host:worlds/read" | "host:worlds/manage" | "host:saved-worlds/manage" => {
            worlds::worlds(import)
        }
        "host:blocks/write" => worlds::blocks(import),
        "host:display/write" => display::link(import),
        "host:entities/read" | "host:entities/write" => entities::entities(import),
        "host:npcs/write" => entities::npcs(import),
        _ => None,
    }
}
