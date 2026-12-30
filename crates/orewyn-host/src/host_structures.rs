//! The host contract `host:structures/query`: checks a search and hands it to the search
//! thread.

use std::sync::Arc;

use crate::kernel::{Job, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use wasmtime::component::LinkerInstance;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{STRUCTURES, failed};
use crate::plugin::host::host_biomes;
use crate::plugin::host::host_nearest;
use crate::plugin::host::later;
use crate::plugin::host::locate::{Search, Work};
use crate::plugin::host::services::HostServices;

/// The largest radius, in placement cells: the one of the `/locate` command.
const MAX_RADIUS: u32 = 100;
/// The longest ID that a search takes.
const MAX_NAME: usize = 256;
/// The largest x and z, in blocks: the world border.
const BORDER: i32 = 30_000_000;

/// Whether the searches of the search thread answer `function`: `host:structures/query`,
/// and `locate-biome`, `locate-point` and `fetch-biomes` of `host:blocks/read`.
pub(crate) fn answers(contract: &str, function: &str) -> bool {
    let blocks = function.starts_with("locate-") || function == "fetch-biomes";
    contract == STRUCTURES || (contract == "host:blocks/read" && blocks)
}

/// Defines one of these functions for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    if function.starts_with("locate-") {
        return host_nearest::link(def, function, services, worlds);
    }
    if function == "fetch-biomes" {
        return host_biomes::link(def, function, services, worlds);
    }
    let (services, worlds) = (Arc::clone(services), Arc::clone(worlds));
    let find = function == "find";
    later::link(def, function, "search for structures", move |data, args| {
        if find {
            tagged(&services, &worlds, data, args)
        } else {
            nearest(&services, &worlds, data, args)
        }
    })
}

fn nearest(
    services: &HostServices,
    worlds: &Worlds,
    data: &Ctx,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [
        Value::Handle(world),
        Value::Str(structure),
        Value::Bytes(from),
        Value::U32(radius),
    ] = args
    else {
        return Err(crate::plugin::host::host_api::bad("nearest"));
    };
    let caller = &data.caller;
    let from = position(from)?;
    check_name(structure)?;
    let radius = i32::try_from(*radius)
        .ok()
        .filter(|_| *radius <= MAX_RADIUS)
        .ok_or_else(|| ContractError::Failed(format!("the radius is at most {MAX_RADIUS}")))?;
    // From the view of the call, as every read of the world.
    let view = data.reading.of(worlds, &caller.plugin);
    let searched = view.searchable(*world).map_err(ContractError::Failed)?;
    let reply = later::open(worlds, caller, Job::Search)?;
    let ticket = reply.ticket;
    let work = Work::Structure {
        world: searched,
        structure: structure.clone(),
        from,
        radius,
    };
    services.structures.submit(Search { work, reply });
    Ok(Value::U64(ticket))
}

/// `find`, which searches as `/locate structure` does.
fn tagged(
    services: &HostServices,
    worlds: &Worlds,
    data: &Ctx,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [
        Value::Handle(world),
        Value::Str(structure),
        Value::Bytes(from),
    ] = args
    else {
        return Err(crate::plugin::host::host_api::bad("find"));
    };
    let from = position(from)?;
    check_name(structure)?;
    let view = data.reading.of(worlds, &data.caller.plugin);
    let searched = view.searchable(*world).map_err(ContractError::Failed)?;
    let reply = later::open(worlds, &data.caller, Job::Search)?;
    let ticket = reply.ticket;
    let work = Work::Tagged {
        world: searched,
        structure: structure.clone(),
        from,
    };
    services.structures.submit(Search { work, reply });
    Ok(Value::U64(ticket))
}

fn position(bytes: &[u8]) -> Result<[i32; 3], ContractError> {
    let (words, rest) = bytes.as_chunks::<4>();
    let ([x, y, z], []) = (words, rest) else {
        return Err(failed("a position is 12 bytes".to_owned()));
    };
    check_position([*x, *y, *z].map(i32::from_le_bytes))
}

/// The position that a search starts at, if it is inside the world border.
pub(crate) fn check_position(at: [i32; 3]) -> Result<[i32; 3], ContractError> {
    if at.iter().any(|v| !(-BORDER..=BORDER).contains(v)) {
        return Err(failed(format!("a position is within {BORDER} blocks of 0")));
    }
    Ok(at)
}

/// Bounds what a search looks for.
pub(crate) fn check_name(name: &str) -> Result<(), ContractError> {
    if name.len() > MAX_NAME {
        return Err(failed(format!("a searched ID is at most {MAX_NAME} bytes")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::position;

    #[test]
    fn a_position_is_three_words_inside_the_border() {
        let bytes = |v: [i32; 3]| v.map(i32::to_le_bytes).concat();
        assert_eq!(position(&bytes([1, -2, 3])).ok(), Some([1, -2, 3]));
        assert!(position(&bytes([30_000_001, 0, 0])).is_err());
        assert!(position(&bytes([0, i32::MIN, 0])).is_err());
        assert!(position(&[0; 11]).is_err());
        assert!(position(&[0; 16]).is_err());
    }
}
