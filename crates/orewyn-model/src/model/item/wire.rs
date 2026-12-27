//! Reads items that a plugin sent, packed as `orewyn_shared::world::item_stacks` says.

use std::sync::Arc;

use orewyn_shared::world::item_stacks::{self, Stack};

use super::{
    ItemData, ItemStack, MAX_COMPONENT_BYTES, MAX_COMPONENT_DEPTH, SlotStacks, keeps_components,
};

/// The most entries of one call: more than any screen has slots.
const MAX_ENTRIES: usize = 256;

fn stack(data: &ItemData, sent: Stack<'_>, most: Option<u8>) -> Result<ItemStack, String> {
    let kind = data
        .table
        .get(sent.item)
        .ok_or_else(|| format!("no item `{}`", sent.item))?;
    let most = most.unwrap_or(kind.max_stack);
    if sent.count > most {
        return Err(format!(
            "a stack of {} has a count of 1 to {most}, not {}",
            kind.name, sent.count
        ));
    }
    if let Some(format) = &data.format {
        format.check_components(sent.components)?;
    }
    if !keeps_components(sent.components) {
        return Err(format!(
            "an item keeps at most {MAX_COMPONENT_BYTES} bytes of components, \
             nested at most {MAX_COMPONENT_DEPTH} deep"
        ));
    }
    Ok(ItemStack {
        kind: Arc::clone(kind),
        count: sent.count,
        damage: sent.damage.min(kind.max_damage),
        components: sent.components.into(),
    })
}

/// Reads packed items. `most` is the highest count of an entry; `None` for the item's own limit.
///
/// # Errors
///
/// Bytes that do not read, or a stack that cannot exist.
pub fn read_items(data: &ItemData, bytes: &[u8], most: Option<u8>) -> Result<SlotStacks, String> {
    let entries = item_stacks::read(bytes).map_err(|e| e.to_string())?;
    if entries.len() > MAX_ENTRIES {
        return Err(format!("at most {MAX_ENTRIES} items in one call"));
    }
    entries
        .into_iter()
        .map(|e| {
            let stack = e.stack.map(|s| stack(data, s, most)).transpose()?;
            Ok((e.slot, stack))
        })
        .collect()
}
