//! `fetch-biomes` of `host:blocks/read`: checks the positions and has the search thread ask
//! the generator ([ADR-3208](../../../../../docs/adr/ADR-3208-a-plugin-draws-the-biome-preview-of-a-loot-map.md)).

use std::sync::Arc;

use crate::kernel::{Job, Worlds};
use crate::plugin::contracts::Value;
use orewyn_shared::world::codec::decode_block_positions;
use wasmtime::component::LinkerInstance;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_structures::check_position;
use crate::plugin::host::later;
use crate::plugin::host::locate::{Search, Work};
use crate::plugin::host::services::HostServices;

/// The most positions of one call: one for each pixel of a map.
const MAX_POSITIONS: usize = 128 * 128;

/// Defines `function` for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds) = (Arc::clone(services), Arc::clone(worlds));
    later::link(def, function, "fetch biomes", move |data, args| {
        let [Value::Handle(world), Value::Bytes(positions)] = args else {
            return Err(bad("fetch-biomes"));
        };
        let positions = decode_block_positions(positions)
            .filter(|at| (1..=MAX_POSITIONS).contains(&at.len()))
            .ok_or_else(|| {
                failed(format!(
                    "a call names 1 to {MAX_POSITIONS} positions of 12 bytes"
                ))
            })?;
        for at in &positions {
            check_position([at.x, at.y, at.z])?;
        }
        // From the view of the call, as every read of the world.
        let view = data.reading.of(&worlds, &data.caller.plugin);
        let world = view.searchable(*world).map_err(failed)?;
        let reply = later::open(&worlds, &data.caller, Job::Search)?;
        let ticket = reply.ticket;
        let work = Work::BiomesAt { world, positions };
        services.structures.submit(Search { work, reply });
        Ok(Value::U64(ticket))
    })
}
