//! The host contract `host:old-chunks/read`: the chunks of an older version, which a plugin
//! generator blends new terrain with
//! ([ADR i1529](../../../docs/adr/i1529-plugin-generators-answer-searches.md)).

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::codec::encode_old_chunk;

use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let ("old", [Value::Handle(world), Value::S32(x), Value::S32(z)]) = (function, args) else {
        return Err(bad(function));
    };
    let (id, _) = worlds
        .row_of(*world)
        .ok_or_else(|| failed("not a live world handle"))?;
    let old = match worlds.old_chunks(&id) {
        Some(storage) => storage
            .old_chunk(&id, ChunkPos { x: *x, z: *z })
            .map_err(failed)?,
        None => None,
    };
    Ok(Value::Bytes(encode_old_chunk(old.as_ref())))
}
