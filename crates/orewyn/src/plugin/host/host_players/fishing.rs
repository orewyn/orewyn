//! The bite on a player's fishing line: `host:players/change.bite` and `end-bite` ([ADR-0583](../../../../docs/adr/ADR-0583-plugins-run-fishing.md)).

use super::failed;
use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::Baited;
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_items;

/// The most experience points and durability that one bite holds.
const MOST_EXPERIENCE: u32 = 100_000;
const MOST_WEAR: u32 = 1000;

/// Answers a call that changes a line; `None` for any other call.
pub(super) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    (function, player, rest): (&str, Handle, &[Value]),
) -> Option<Result<Value, ContractError>> {
    let op = match (contract, function, rest) {
        ("host:players/change", "end-bite", []) => Ok(None),
        (
            "host:players/change",
            "bite",
            [
                Value::Bytes(catch),
                Value::U32(experience),
                Value::U32(wear),
            ],
        ) => baited(worlds, catch, *experience, *wear).map(|b| Some(Box::new(b))),
        _ => return None,
    };
    Some(op.and_then(|baited| {
        worlds
            .client_op(by, player, ClientOp::Bite(baited))
            .map(|()| Value::Unit)
            .map_err(failed)
    }))
}

fn baited(
    worlds: &Worlds,
    catch: &[u8],
    experience: u32,
    wear: u32,
) -> Result<Baited, ContractError> {
    if experience > MOST_EXPERIENCE || wear > MOST_WEAR {
        return Err(failed(format!(
            "at most {MOST_EXPERIENCE} experience points and {MOST_WEAR} wear"
        )));
    }
    let data = worlds.item_data().map_err(failed)?;
    let catch = host_items::read(&data, catch, None)?;
    Ok(Baited {
        catch: catch.into_iter().filter_map(|(_, stack)| stack).collect(),
        experience,
        wear,
    })
}
