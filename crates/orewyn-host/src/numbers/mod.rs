//! The host functions that take or give numbers. They are linked with static types, so a call
//! formats and parses no text and allocates nothing for its numbers
//!.

mod advancements;
mod attributes;
mod clients;
mod deed_moves;
mod deeds;
mod display;
mod entities;
mod entities_any;
mod ground;
mod instance;
mod leashes;
mod loot;
mod online;
mod operate;
mod operations;
mod permissions;
mod players;
mod profile;
mod recipes;
mod rest;
mod worlds;

use std::sync::Arc;

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle};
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

/// Who calls, and what it calls on.
pub(super) struct Call<'a> {
    worlds: &'a Worlds,
    caller: &'a Caller,
}

impl<'a> Call<'a> {
    /// The worlds and the sender.
    pub(super) fn by(&self) -> (&'a Worlds, Sender<'a>) {
        let by = Sender {
            plugin: &self.caller.plugin,
            call: self.caller.call,
        };
        (self.worlds, by)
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
                let view = read.then(|| data.reading.of(&worlds, &data.caller.plugin));
                let call = Call {
                    worlds: view.as_deref().unwrap_or(&worlds),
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
        "host:players/read" => online::players(import),
        "host:players/nickname" => profile::nickname(import),
        "host:players/skin" => profile::skin(import),
        "host:players/state" | "host:players/change" => players::body(import),
        "host:clients/read" | "host:clients/manage" => clients::client(import),
        "host:worlds/read" | "host:worlds/manage" | "host:saved-worlds/manage" => {
            worlds::worlds(import)
        }
        "host:blocks/write" => match import.function {
            "spawn-tnt" | "spawn-falling-block" => deeds::spawns(import),
            _ => worlds::blocks(import),
        },
        "host:loot/tables" => loot::link(import),
        "host:recipes/read" => recipes::link(import),
        "host:advancements/read" => advancements::link(import),
        "host:display/write" => display::link(import),
        "host:entities/read" => match import.function {
            "mobs" | "items" | "carts" | "clouds" | "leashes" => deeds::reads(import),
            _ => entities::entities(import),
        },
        "host:entities/write" => match import.function {
            "spawn-item"
            | "spawn-experience"
            | "spawn-projectile"
            | "spawn-minecart"
            | "spawn-minecart-from"
            | "summon" => deeds::spawns(import),
            "take-item" | "move-item-into" | "push-cart" | "set-cloud-radius"
            | "take-into-hive" | "release-from-hive" | "move-to-shoulder" | "take-off-shoulder"
            | "restart-spawner" => deed_moves::moves(import),
            _ => entities::entities(import),
        },
        "host:entities/any" => entities_any::any(import),
        "host:npcs/write" => entities::npcs(import),
        "host:instance/manage" => instance::link(import),
        "host:instance/operate" => operate::link(import),
        "host:instance/backups" => operations::backups(import),
        "host:instance/pregeneration" => operations::pregeneration(import),
        "host:instance/profiler" => operations::profiler(import),
        "host:mobs/ground" => ground::link(import),
        "host:permissions/read" => permissions::link(import),
        _ => None,
    }
}
