//! `host:worlds/read` of the world directory, and of one world named by its handle or by a
//! player's.

use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};

/// The reads that name no handle.
pub(crate) fn directory(
    worlds: &Worlds,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        ("all", []) => Ok(Value::Str(worlds.list().join("\n"))),
        ("default-world", []) => Ok(Value::Str(worlds.default_world().to_owned())),
        ("lookup", [Value::Str(id)]) => worlds
            .row(id)
            .map(|r| Value::Handle(r.handle))
            .ok_or_else(|| failed(format!("no world `{id}`"))),
        _ => Err(bad(function)),
    }
}

pub(crate) fn read(worlds: &Worlds, function: &str, h: Handle) -> Result<Value, ContractError> {
    if function == "world-of" {
        let id = worlds
            .world_of(h)
            .ok_or_else(|| failed("not a live player handle"))?;
        return worlds
            .row(&id)
            .map(|r| Value::Handle(r.handle))
            .ok_or_else(|| failed("the world is gone"));
    }
    // Plugins ask this often: it copies no ID and no row.
    if function == "player-count" {
        return worlds
            .player_count(h)
            .map(Value::U32)
            .ok_or_else(|| failed("not a live world handle"));
    }
    let (id, row) = worlds
        .row_of(h)
        .ok_or_else(|| failed("not a live world handle"))?;
    match function {
        "id" => Ok(Value::Str(id)),
        "kind" => Ok(Value::Str(
            if row.persistent {
                "persistent"
            } else if row.saved {
                "saved"
            } else {
                "temporary"
            }
            .to_owned(),
        )),
        "time" => Ok(Value::U64(worlds.day_time(&id))),
        "game-time" => Ok(Value::U64(worlds.game_time(&id))),
        "seed" => Ok(Value::S64(row.seed)),
        "forced-chunks" => Ok(Value::Str(
            worlds
                .forced_chunks(&id)
                .iter()
                .map(|c| format!("{} {}", c.x, c.z))
                .collect::<Vec<_>>()
                .join("\n"),
        )),
        other => Err(bad(other)),
    }
}
