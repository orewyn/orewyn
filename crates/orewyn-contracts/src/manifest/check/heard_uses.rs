//! The keys of an event subscription that only one event takes.

use std::collections::BTreeSet;

use crate::plugin::manifest::{EventSub, is_identifier};

/// The only event that is about one item and one block which a subscription can choose.
const ITEM_ON_BLOCK: &str = "orewyn:player/use-item-on-block";

/// The only event that a subscription can hear while players are online alone.
const TICK: &str = "orewyn:instance/tick";

/// `items` names items and `blocks` names blocks, on the event of an item used on a block
/// alone. `when` is for the tick alone.
pub(super) fn check(id: &str, sub: &EventSub) -> Result<(), String> {
    if sub.when.is_some() && id != TICK {
        return Err(format!("{id}: only {TICK} takes `when`"));
    }
    names(
        id,
        "items",
        "an item",
        "minecraft:honeycomb",
        sub.items.as_ref(),
    )?;
    names(
        id,
        "blocks",
        "a block",
        "minecraft:copper_block",
        sub.blocks.as_ref(),
    )
}

fn names(
    id: &str,
    key: &str,
    what: &str,
    example: &str,
    list: Option<&BTreeSet<String>>,
) -> Result<(), String> {
    let Some(list) = list else {
        return Ok(());
    };
    if id != ITEM_ON_BLOCK {
        return Err(format!("{id}: only {ITEM_ON_BLOCK} takes `{key}`"));
    }
    if list.is_empty() {
        return Err(format!(
            "{id}: `{key}` is empty; leave it out to hear of them all"
        ));
    }
    match list.iter().find(|name| !is_identifier(name)) {
        Some(name) => Err(format!("{id}: `{name}` is not {what}, such as `{example}`")),
        None => Ok(()),
    }
}
