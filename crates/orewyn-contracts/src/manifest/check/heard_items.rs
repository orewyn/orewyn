//! The `items` of an event subscription.

use crate::plugin::manifest::{EventSub, is_identifier};

/// The only event that is about one item which a subscription can choose.
const ITEM_ON_BLOCK: &str = "orewyn:player/use-item-on-block";

/// `items` names items, on the event of an item used on a block alone.
pub(super) fn check(id: &str, sub: &EventSub) -> Result<(), String> {
    let Some(items) = &sub.items else {
        return Ok(());
    };
    if id != ITEM_ON_BLOCK {
        return Err(format!("{id}: only {ITEM_ON_BLOCK} takes `items`"));
    }
    if items.is_empty() {
        return Err(format!(
            "{id}: `items` is empty; leave it out to hear of every item"
        ));
    }
    match items.iter().find(|item| !is_identifier(item)) {
        Some(item) => Err(format!(
            "{id}: `{item}` is not an item, such as `minecraft:honeycomb`"
        )),
        None => Ok(()),
    }
}
