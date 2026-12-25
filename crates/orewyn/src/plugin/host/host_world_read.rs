//! `host:worlds/read` of one world, named by its handle or by a player's.

use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};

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
        "spawn" => Ok(Value::Str(format!(
            "{} {} {}",
            row.spawn.0, row.spawn.1, row.spawn.2
        ))),
        "player-count" => Ok(Value::U32(row.players)),
        "time" => Ok(Value::U64(worlds.day_time(&id))),
        other => Err(bad(other)),
    }
}
