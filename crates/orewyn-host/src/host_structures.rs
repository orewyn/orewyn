//! The host contract `host:structures/query`: checks a search and hands it to the search
//! thread.

use std::sync::Arc;

use orewyn_contracts::{ContractError, Value};
use orewyn_kernel::{Sender, Worlds};
use orewyn_model::HostReply;
use wasmtime::component::LinkerInstance;

use crate::ctx::Ctx;
use crate::locate::Search;
use crate::services::HostServices;
use crate::val::{result_val, to_value};

/// The largest radius, in placement cells: the one of the `/locate` command.
const MAX_RADIUS: u32 = 100;
/// The longest structure ID.
const MAX_NAME: usize = 256;
/// The largest x and z, in blocks: the world border.
const BORDER: i32 = 30_000_000;

/// Defines `nearest` for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds) = (Arc::clone(services), Arc::clone(worlds));
    def.func_new(function, move |cx, _, params, results| {
        let data = cx.data();
        let answer = if data.deciding {
            Err(ContractError::Failed(
                "a decide handler cannot search for structures".to_owned(),
            ))
        } else {
            params
                .iter()
                .map(to_value)
                .collect::<Result<Vec<_>, _>>()
                .map_err(ContractError::BadCall)
                .and_then(|args| nearest(&services, &worlds, data, &args))
        };
        if let Some(result) = results.first_mut() {
            *result = result_val(answer);
        }
        Ok(())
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
        return Err(crate::host_api::bad("nearest"));
    };
    let caller = &data.caller;
    crate::host_api::outside_region(worlds, caller, args)?;
    let from = position(from).map_err(ContractError::Failed)?;
    if structure.len() > MAX_NAME {
        return Err(ContractError::Failed(format!(
            "a structure ID is at most {MAX_NAME} bytes"
        )));
    }
    let radius = i32::try_from(*radius)
        .ok()
        .filter(|_| *radius <= MAX_RADIUS)
        .ok_or_else(|| ContractError::Failed(format!("the radius is at most {MAX_RADIUS}")))?;
    let searched = worlds.searchable(*world).map_err(ContractError::Failed)?;
    let ticket = worlds
        .search_ticket(&Sender {
            plugin: &caller.plugin,
            world: caller.world.as_deref(),
            region: caller.region,
        })
        .map_err(ContractError::Failed)?;
    let search = Search {
        world: searched,
        structure: structure.clone(),
        from,
        radius,
        reply: HostReply {
            plugin: caller.plugin.clone(),
            world: caller.world.clone().unwrap_or_default(),
            region: caller.region,
            ticket,
            bytes: Vec::new(),
        },
    };
    services
        .structures
        .submit(search)
        .map_err(ContractError::Failed)?;
    Ok(Value::U64(ticket))
}

fn position(bytes: &[u8]) -> Result<[i32; 3], String> {
    let (words, rest) = bytes.as_chunks::<4>();
    let ([x, y, z], []) = (words, rest) else {
        return Err("a position is 12 bytes".to_owned());
    };
    let at = [*x, *y, *z].map(i32::from_le_bytes);
    if at.iter().any(|v| !(-BORDER..=BORDER).contains(v)) {
        return Err(format!("a position is within {BORDER} blocks of 0"));
    }
    Ok(at)
}

#[cfg(test)]
mod tests {
    use super::position;

    #[test]
    fn a_position_is_three_words_inside_the_border() {
        let bytes = |v: [i32; 3]| v.map(i32::to_le_bytes).concat();
        assert_eq!(position(&bytes([1, -2, 3])), Ok([1, -2, 3]));
        assert!(position(&bytes([30_000_001, 0, 0])).is_err());
        assert!(position(&bytes([0, i32::MIN, 0])).is_err());
        assert!(position(&[0; 11]).is_err());
        assert!(position(&[0; 16]).is_err());
    }
}
