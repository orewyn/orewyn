//! `locate-biome` and `locate-point` of `host:blocks/read`: checks a search and has the
//! search thread run it.

use std::sync::Arc;

use crate::kernel::{Job, Sender, Worlds};
use crate::plugin::contracts::Value;
use wasmtime::component::LinkerInstance;

use crate::model::HostReply;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_structures::{check_name, check_position};
use crate::plugin::host::later;
use crate::plugin::host::locate::{Search, Work};
use crate::plugin::host::services::HostServices;

/// Defines `function`, `locate-biome` or `locate-point`, for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds) = (Arc::clone(services), Arc::clone(worlds));
    let biome = function == "locate-biome";
    later::link(def, function, "search the world", move |data, args| {
        let [
            Value::Handle(world),
            Value::S32(x),
            Value::S32(y),
            Value::S32(z),
            Value::Str(name),
        ] = args
        else {
            return Err(bad("nearest"));
        };
        let from = check_position([*x, *y, *z])?;
        check_name(name)?;
        let ticket = if biome {
            // From the view of the call, as every read of the world.
            let view = data.reading.of(&worlds, &data.caller.plugin);
            let world = view.searchable(*world).map_err(failed)?;
            let reply = later::open(&worlds, &data.caller, Job::Search)?;
            let ticket = reply.ticket;
            let work = Work::Biome {
                world,
                biome: name.clone(),
                from,
            };
            services.structures.submit(Search { work, reply });
            ticket
        } else {
            let by = Sender {
                plugin: &data.caller.plugin,
                call: data.caller.call,
            };
            let services = Arc::clone(&services);
            let plugin = data.caller.plugin.clone();
            let run = move |ticket, search| {
                let reply = HostReply {
                    plugin,
                    ticket,
                    bytes: Vec::new(),
                };
                let work = Work::Point(search);
                services.structures.submit(Search { work, reply });
            };
            worlds
                .locate_point(&by, *world, from, name, run)
                .map_err(failed)?
        };
        Ok(Value::U64(ticket))
    })
}
