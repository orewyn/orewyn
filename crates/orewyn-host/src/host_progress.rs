//! The host contracts `host:progress`: statistics, advancements, toasts and the
//! recipes of the recipe book
//! ([ADR-0379](../../../docs/adr/ADR-0379-plugins-change-progress.md),
//! [ADR-0821](../../../docs/adr/ADR-0821-plugins-give-and-take-recipes.md)).

mod toast;

use crate::plugin::host::host_worlds::done;
use std::fmt::Write as _;

use crate::kernel::{ClientOp, ClientRow, Sender, Worlds};
use crate::model::statistics::StatType;
use crate::model::{AdvancementState, Deed, DeedItem, Handover};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_entities::{any::uuid, living_kind};
use crate::plugin::host::host_items;
use toast::toast;

/// The largest stack of an item.
const MAX_COUNT: u8 = 99;

/// Answers one call; the player handle is the first argument of every function.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let row = worlds.client(player).map_err(failed)?;
    let held = worlds.progress_of(player);
    let state = |id: &str| -> Result<AdvancementState, ContractError> {
        let advancements = row.advancements.as_ref();
        let advancements = advancements.ok_or_else(|| failed("there are no advancements"))?;
        let frozen = held.as_ref().and_then(|h| h.advancements.as_ref());
        let state = frozen.map_or_else(|| advancements.lock().state(id), |f| f.state(id));
        state.ok_or_else(|| failed(format!("no advancement `{id}`")))
    };
    let send = |op| done(worlds.client_op(by, player, op));
    match (contract, function, rest) {
        ("host:progress/read", "advancement", [Value::Str(id)]) => {
            Ok(Value::Str(lines(&state(id)?)))
        }
        ("host:progress/read", "statistic", [Value::Str(kind), Value::Str(key)]) => {
            let (kind, key) = statistic(worlds, kind, key)?;
            let value = held.as_ref().map_or_else(
                || row.statistics.lock().get(kind, &key),
                |h| h.statistics.get(kind, &key),
            );
            Ok(Value::S32(value))
        }
        ("host:progress/read", "recipe-changes", [Value::Str(name), Value::Bool(give)]) => {
            recipe_changes(worlds, &row, name, *give)
        }
        ("host:progress/write", "grant" | "revoke", [Value::Str(id), Value::Str(criterion)]) => {
            let known = state(id)?;
            let criterion = Some(criterion.clone()).filter(|c| !c.is_empty());
            if let Some(name) = &criterion
                && !known.criteria.iter().any(|(n, _)| n == name)
            {
                return Err(failed(format!("`{id}` has no criterion `{name}`")));
            }
            send(ClientOp::Advancement {
                id: id.clone(),
                criterion,
                grant: function == "grant",
            })
        }
        (
            "host:progress/write",
            "set-statistic" | "add-statistic",
            [Value::Str(kind), Value::Str(key), Value::S32(value)],
        ) => {
            let (kind, key) = statistic(worlds, kind, key)?;
            send(ClientOp::Statistic {
                kind,
                key,
                value: *value,
                add: function == "add-statistic",
            })
        }
        ("host:progress/write", "give-recipe" | "take-recipe", [Value::Str(name)]) => {
            let items = worlds.item_data().map_err(failed)?;
            if items.recipes.book.named(name).is_none() {
                return Err(failed(format!("the recipe book has no `{name}`")));
            }
            send(ClientOp::Recipe {
                name: name.clone(),
                give: function == "give-recipe",
            })
        }
        ("host:progress/write", "used-ender-eye", [Value::S32(x), Value::S32(z)]) => {
            send(told(Deed::UsedEnderEye { target: [*x, *z] }))
        }
        (
            "host:progress/write",
            "allay-drop-item-on-block",
            [
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::Bytes(item),
            ],
        ) => send(ClientOp::AllayDrop([*x, *y, *z], one_stack(worlds, item)?)),
        ("host:progress/write", "summoned-entity", [Value::Str(kind)]) => send(summoned(kind)?),
        (
            "host:progress/write",
            "villager-trade"
            | "sheared-equipment"
            | "interacted-with-entity"
            | "thrown-item-picked-up-by-entity"
            | "thrown-item-picked-up-by-player",
            [Value::Str(entity), Value::Bytes(item)],
        ) => send(of_entity(worlds, function, entity, item)?),
        ("host:progress/write", "toast", [Value::Str(i), Value::Str(t), Value::Str(f)]) => {
            let [shown, gone] = toast(worlds, i, t, f)?;
            send(ClientOp::Show(shown))?;
            send(ClientOp::Show(gone))
        }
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

/// How many recipes `name` a give, or else a take, would change for the player of `row`.
fn recipe_changes(
    worlds: &Worlds,
    row: &ClientRow,
    name: &str,
    give: bool,
) -> Result<Value, ContractError> {
    let items = worlds.item_data().map_err(failed)?;
    let book = &items.recipes.book;
    let names = book.named(name);
    let names = names.ok_or_else(|| failed(format!("the recipe book has no `{name}`")))?;
    let changes = names
        .iter()
        .filter(|n| book.id(n).is_some() && row.recipes.contains(**n) != give);
    Ok(Value::U32(
        u32::try_from(changes.count()).unwrap_or(u32::MAX),
    ))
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
        _ => ClientOp::Handover {
            how: match function {
                "interacted-with-entity" => Handover::Used,
                "thrown-item-picked-up-by-entity" => Handover::ToEntity,
                _ => Handover::ToPlayer,
            },
            entity,
            item,
        },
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

fn lines(state: &AdvancementState) -> String {
    let mut text = format!("done={}", state.done);
    for (name, at) in &state.criteria {
        let at = at.map_or_else(|| "-".to_owned(), |at| at.to_string());
        // Writing to a String does not fail.
        let _ = write!(text, "\n{name}={at}");
    }
    text
}

/// The counter that `kind` and `key` name, which must be one that clients know: a player's
/// file does not grow with what a plugin makes up.
fn statistic(worlds: &Worlds, kind: &str, key: &str) -> Result<(StatType, String), ContractError> {
    let kind = StatType::ALL.into_iter().find(|t| t.name() == kind);
    let kind = kind.ok_or_else(|| failed("no such kind of statistic"))?;
    let key = if key.contains(':') {
        key.to_owned()
    } else {
        format!("minecraft:{key}")
    };
    let ids = worlds.statistic_ids();
    let ids = ids.ok_or_else(|| failed("this instance has no statistics"))?;
    if ids.of(kind, &key).is_none() {
        return Err(failed(format!("no statistic `{}` of `{key}`", kind.name())));
    }
    Ok((kind, key))
}
