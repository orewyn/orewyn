//! Item stacks as they cross the host contracts, packed as `orewyn_shared::world::item_stacks` says.

use std::sync::Arc;

use crate::model::Text;
use crate::model::item::{ItemData, ItemStack, ItemTable, MAX_COMPONENT_BYTES, SlotStacks};
use crate::plugin::contracts::ContractError;
use orewyn_shared::world::item_stacks::{self, Entry, Stack};

use crate::plugin::host::host_api::failed;

/// The most entries of one call: more than any screen has slots.
const MAX_ENTRIES: usize = 256;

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

fn stack(data: &ItemData, sent: Stack<'_>, most: Option<u8>) -> Result<ItemStack, ContractError> {
    let kind = kind(data, sent.item)?;
    let most = most.unwrap_or(kind.max_stack);
    if sent.count > most {
        return Err(failed(format!(
            "a stack of {} has a count of 1 to {most}, not {}",
            kind.name, sent.count
        )));
    }
    if sent.components.len() > MAX_COMPONENT_BYTES {
        return Err(failed(format!(
            "an item keeps at most {MAX_COMPONENT_BYTES} bytes of components"
        )));
    }
    if let Some(format) = &data.format {
        format.check_components(sent.components).map_err(failed)?;
    }
    Ok(ItemStack {
        kind: Arc::clone(kind),
        count: sent.count,
        damage: sent.damage.min(kind.max_damage),
        components: sent.components.into(),
    })
}

/// Reads packed items. `most` is the highest count of an entry; `None` for the item's own limit.
pub(crate) fn read(
    data: &ItemData,
    bytes: &[u8],
    most: Option<u8>,
) -> Result<SlotStacks, ContractError> {
    let entries = item_stacks::read(bytes).map_err(|e| failed(e.to_string()))?;
    if entries.len() > MAX_ENTRIES {
        return Err(failed(format!("at most {MAX_ENTRIES} items in one call")));
    }
    entries
        .into_iter()
        .map(|e| {
            let stack = e.stack.map(|s| stack(data, s, most)).transpose()?;
            Ok((e.slot, stack))
        })
        .collect()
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
