//! The functions of `host:progress/write` that tell a player's advancements of what a
//! plugin did.

use crate::kernel::{ClientOp, Worlds};
use crate::model::{Deed, DeedItem, Handover};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_entities::{any::uuid, living_kind};
use crate::plugin::host::host_items;

/// The largest stack of an item.
const MAX_COUNT: u8 = 99;

/// The change that the call of `function` asks for.
pub(super) fn op(
    worlds: &Worlds,
    function: &str,
    rest: &[Value],
) -> Result<ClientOp, ContractError> {
    match (function, rest) {
        ("used-ender-eye", [Value::S32(x), Value::S32(z)]) => {
            Ok(told(Deed::UsedEnderEye { target: [*x, *z] }))
        }
        (
            "allay-drop-item-on-block",
            [
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::Bytes(item),
            ],
        ) => Ok(ClientOp::AllayDrop([*x, *y, *z], one_stack(worlds, item)?)),
        ("summoned-entity", [Value::Str(kind)]) => summoned(kind),
        (
            "villager-trade"
            | "sheared-equipment"
            | "interacted-with-entity"
            | "thrown-item-picked-up-by-entity"
            | "thrown-item-picked-up-by-player",
            [Value::Str(entity), Value::Bytes(item)],
        ) => of_entity(worlds, function, entity, item),
        _ => Err(bad(function)),
    }
}

/// A mob of the type `kind` that was built near the player.
fn summoned(kind: &str) -> Result<ClientOp, ContractError> {
    let kind = format!("minecraft:{}", living_kind(kind)?);
    Ok(told(Deed::Summoned(kind)))
}

fn told(deed: Deed) -> ClientOp {
    ClientOp::Deed(Box::new(deed))
}

/// The change that tells of the one stack `item` and the entity `entity`, such as a trade
/// with it.
fn of_entity(
    worlds: &Worlds,
    function: &str,
    entity: &str,
    item: &[u8],
) -> Result<ClientOp, ContractError> {
    let item = one_stack(worlds, item)?;
    let entity = uuid(entity)?;
    Ok(match function {
        "villager-trade" => ClientOp::VillagerTrade {
            villager: entity,
            item,
        },
        "sheared-equipment" => ClientOp::Sheared(entity, item),
        "interacted-with-entity" => ClientOp::Handover(Handover::Used, entity, item),
        "thrown-item-picked-up-by-entity" => ClientOp::Handover(Handover::ToEntity, entity, item),
        _ => ClientOp::Handover(Handover::ToPlayer, entity, item),
    })
}

/// The one stack that packed items hold, as a deed tells of it.
fn one_stack(worlds: &Worlds, item: &[u8]) -> Result<DeedItem, ContractError> {
    let data = worlds.item_data().map_err(failed)?;
    let mut stacks = host_items::read(&data, item, Some(MAX_COUNT))?.into_iter();
    let (Some((_, Some(stack))), None) = (stacks.next(), stacks.next()) else {
        return Err(failed("the item is one stack"));
    };
    Ok(DeedItem {
        name: stack.kind.name.clone(),
        count: stack.count,
        damage: stack.damage,
        components: stack.components,
    })
}
