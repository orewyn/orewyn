//! The deeds that only a plugin knows of.

use crate::kernel::{ClientOp, Worlds};
use crate::model::{Deed, DeedBlock, DeedItem, Handover, ToldDeed};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_entities::{any::uuid, living_kind};
use crate::plugin::host::host_items;

use super::{MAX_COUNT, one_stack, stack_item};

/// The most stacks that a crafter takes.
const INGREDIENTS: usize = 9;

/// Whether `function` is one of these.
pub(super) fn is(function: &str) -> bool {
    matches!(
        function,
        "used-ender-eye"
            | "summoned-entity"
            | "hero-of-the-village"
            | "voluntary-exile"
            | "cured-zombie-villager"
            | "bee-nest-destroyed"
            | "kill-mob-near-sculk-catalyst"
            | "crafter-recipe-crafted"
            | "interacted-with-entity"
            | "thrown-item-picked-up-by-entity"
            | "thrown-item-picked-up-by-player"
            | "allay-drop-item-on-block"
            | "container-loot-generated"
    )
}

/// The change that the call of `function` asks for.
pub(super) fn change(
    worlds: &Worlds,
    function: &str,
    args: &[Value],
) -> Result<ClientOp, ContractError> {
    let deed = match (function, args) {
        ("used-ender-eye", [Value::S32(x), Value::S32(z)]) => {
            return Ok(told(Deed::UsedEnderEye { target: [*x, *z] }));
        }
        ("container-loot-generated", [Value::Str(table)]) => {
            return Ok(told(Deed::ContainerLoot(namespaced(table))));
        }
        ("summoned-entity", [Value::Str(kind)]) => return Ok(told(summoned(kind)?)),
        ("interacted-with-entity", [Value::Str(mob), Value::Bytes(item)]) => {
            return handover(worlds, Handover::Used, mob, item);
        }
        ("thrown-item-picked-up-by-entity", [Value::Str(mob), Value::Bytes(item)]) => {
            return handover(worlds, Handover::ToEntity, mob, item);
        }
        ("thrown-item-picked-up-by-player", [Value::Str(mob), Value::Bytes(item)]) => {
            return handover(worlds, Handover::ToPlayer, mob, item);
        }
        (
            "allay-drop-item-on-block",
            [
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::Bytes(item),
            ],
        ) => {
            return Ok(ClientOp::AllayDrop([*x, *y, *z], one_stack(worlds, item)?));
        }
        ("hero-of-the-village", []) => ToldDeed::HeroOfTheVillage,
        ("voluntary-exile", []) => ToldDeed::VoluntaryExile,
        ("cured-zombie-villager", [Value::Str(zombie), Value::Str(villager)]) => {
            return Ok(ClientOp::CuredZombieVillager {
                zombie: uuid(zombie)?,
                villager: uuid(villager)?,
            });
        }
        ("kill-mob-near-sculk-catalyst", [Value::Str(mob)]) => {
            return Ok(ClientOp::Bloomed(uuid(mob)?));
        }
        ("bee-nest-destroyed", [Value::Str(state), Value::Bytes(tool), Value::U32(bees)]) => {
            ToldDeed::BeeNestDestroyed {
                block: block(worlds, state)?,
                tool: held(worlds, tool)?,
                bees: *bees,
            }
        }
        ("crafter-recipe-crafted", [Value::Str(recipe), Value::Bytes(ingredients)]) => {
            ToldDeed::CrafterCrafted {
                recipe: recipe.clone(),
                ingredients: stacks(worlds, ingredients)?,
            }
        }
        _ => return Err(bad(function)),
    };
    Ok(told(Deed::Told(deed)))
}

/// An item that passed between the player and the mob `mob`.
fn handover(
    worlds: &Worlds,
    how: Handover,
    mob: &str,
    item: &[u8],
) -> Result<ClientOp, ContractError> {
    let item = one_stack(worlds, item)?;
    Ok(ClientOp::Handover(how, uuid(mob)?, item))
}

fn told(deed: Deed) -> ClientOp {
    ClientOp::Deed(Box::new(deed))
}

/// `id` with the namespace `minecraft` if it names none.
fn namespaced(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// A mob of the type `kind` that was built near the player.
fn summoned(kind: &str) -> Result<Deed, ContractError> {
    let kind = format!("minecraft:{}", living_kind(kind)?);
    Ok(Deed::Summoned(kind))
}

/// The block of a written state, with every property.
fn block(worlds: &Worlds, state: &str) -> Result<DeedBlock, ContractError> {
    let id = worlds.state_id(state).map_err(failed)?;
    let full = worlds.state_name(id).map_err(failed)?;
    let (name, properties) = full.split_once('[').unwrap_or((&full, ""));
    let properties = properties.trim_end_matches(']').split(',');
    let state = properties.filter_map(|p| p.split_once('='));
    Ok(DeedBlock {
        name: name.to_owned(),
        state: state.map(|(k, v)| (k.to_owned(), v.to_owned())).collect(),
    })
}

/// The stack of a tool, which no bytes leave out.
fn held(worlds: &Worlds, tool: &[u8]) -> Result<Option<DeedItem>, ContractError> {
    if tool.is_empty() {
        return Ok(None);
    }
    one_stack(worlds, tool).map(Some)
}

fn stacks(worlds: &Worlds, packed: &[u8]) -> Result<Vec<DeedItem>, ContractError> {
    let data = worlds.item_data().map_err(failed)?;
    let stacks = host_items::read(&data, packed, Some(MAX_COUNT))?;
    if stacks.len() > INGREDIENTS {
        return Err(failed(format!(
            "a crafter takes at most {INGREDIENTS} stacks"
        )));
    }
    let stacks = stacks.into_iter().filter_map(|(_, stack)| stack);
    Ok(stacks.map(stack_item).collect())
}
