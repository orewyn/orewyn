//! Item stacks as they cross the host contracts, packed as `orewyn_shared::world::item_stacks` says.

use std::sync::Arc;

use crate::model::Text;
use crate::model::item::{ItemData, ItemStack, ItemTable, SlotStacks};
use crate::plugin::contracts::ContractError;
use orewyn_shared::world::item_stacks::{self, Entry, Stack};

use crate::plugin::host::host_api::failed;

/// A text of the SDK's wire form. An item that a hover shows must be one of the data.
pub(crate) fn text(items: &ItemTable, bytes: &[u8]) -> Result<Text, ContractError> {
    let mut text = message(items, bytes)?;
    text.drop_plugin_clicks();
    Ok(text)
}

/// The text of a sent message, which keeps its plugin clicks.
pub(crate) fn message(items: &ItemTable, bytes: &[u8]) -> Result<Text, ContractError> {
    Text::from_wire(bytes, &|id| items.get(id).is_some()).map_err(failed)
}

/// The item of a name; `minecraft:` may be left out.
pub(crate) fn kind<'a>(
    data: &'a ItemData,
    name: &str,
) -> Result<&'a Arc<crate::model::item::ItemKind>, ContractError> {
    data.table
        .get(name)
        .ok_or_else(|| failed(format!("no item `{name}`")))
}

/// Reads packed items. `most` is the highest count of an entry; `None` for the item's own limit.
pub(crate) fn read(
    data: &ItemData,
    bytes: &[u8],
    most: Option<u8>,
) -> Result<SlotStacks, ContractError> {
    crate::model::item::read_items(data, bytes, most).map_err(failed)
}

/// Packs stacks for a plugin.
pub(crate) fn pack<'a>(out: &mut Vec<u8>, slots: impl Iterator<Item = (u8, &'a ItemStack)>) {
    for (slot, stack) in slots {
        let stack = Stack {
            count: stack.count,
            item: &stack.kind.name,
            damage: stack.damage,
            components: &stack.components,
        };
        item_stacks::write(
            out,
            &Entry {
                slot,
                stack: Some(stack),
            },
        );
    }
}
