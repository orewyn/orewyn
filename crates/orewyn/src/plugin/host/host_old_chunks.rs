//! The host contract `host:old-chunks/read`: the chunks of an older version, which a plugin
//! generator blends new terrain with
//! ([ADR-0558](../../../docs/adr/ADR-0558-plugin-generators-answer-searches.md)).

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
    let [
        Value::Handle(world),
        Value::S32(x),
        Value::S32(z),
        rest @ ..,
    ] = args
    else {
        return Err(bad(function));
    };
    let (id, _) = worlds
        .row_of(*world)
        .ok_or_else(|| failed("not a live world handle"))?;
    let storage = worlds.old_chunks(&id);
    let at = ChunkPos { x: *x, z: *z };
    match (function, rest) {
        ("old", []) => {
            let old = match storage {
                Some(storage) => storage.old_chunk(&id, at).map_err(failed)?,
                None => None,
            };
            Ok(Value::Bytes(encode_old_chunk(old.as_ref())))
        }
        ("keep-heights", [Value::Bytes(heights)]) => {
            // One height for each column of a chunk and its edges; more is not a chunk.
            let (whole, rest) = heights.as_chunks::<4>();
            if !rest.is_empty() || whole.len() > MAX_HEIGHTS {
                return Err(failed("not the heights of a chunk"));
            }
            let heights: Vec<f32> = whole.iter().map(|b| f32::from_le_bytes(*b)).collect();
            if let Some(storage) = storage {
                storage.keep_blending_heights(&id, at, &heights);
            }
            Ok(Value::Unit)
        }
        _ => Err(bad(function)),
    }
}

/// More than the heights that blending computes for one chunk.
const MAX_HEIGHTS: usize = 256;
