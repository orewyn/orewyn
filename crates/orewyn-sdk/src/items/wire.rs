//! Items as they cross the host contracts.

use alloc::vec::Vec;

use orewyn_shared::nbt;
use orewyn_shared::world::item_stacks::{self, Entry, Stack};
use orewyn_shared::world::tag::Compound;

use super::Item;
use crate::error::Error;

/// Appends one entry. `None` empties the slot.
pub(crate) fn pack(out: &mut Vec<u8>, slot: u8, item: Option<&Item>) -> Result<(), Error> {
    let Some(item) = item else {
        item_stacks::write(out, &Entry { slot, stack: None });
        return Ok(());
    };
    if item.count == 0 || item.id.len() > usize::from(u8::MAX) {
        return Err(Error::new(
            "an item has a count of at least 1 and a short name",
        ));
    }
    let components = if item.components.is_empty() {
        Vec::new()
    } else {
        nbt::write_unnamed(&item.components)
    };
    let stack = Stack {
        count: item.count,
        item: &item.id,
        damage: item.damage,
        components: &components,
    };
    let entry = Entry {
        slot,
        stack: Some(stack),
    };
    item_stacks::write(out, &entry);
    Ok(())
}

/// Entries packed one after another, as the host takes a list of them.
pub(crate) fn packed<'a>(
    slots: impl IntoIterator<Item = (u8, Option<&'a Item>)>,
) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    for (slot, item) in slots {
        pack(&mut out, slot, item)?;
    }
    Ok(out)
}

/// The slots that hold something.
pub(crate) fn unpack(bytes: &[u8]) -> Result<Vec<(u8, Item)>, Error> {
    let all = entries(bytes)?.into_iter();
    Ok(all.filter_map(|(slot, item)| Some((slot, item?))).collect())
}

/// Every entry, the empty slots too.
pub(crate) fn entries(bytes: &[u8]) -> Result<Vec<(u8, Option<Item>)>, Error> {
    let bad = |_| Error::new("the instance sent items that do not read");
    item_stacks::read(bytes)
        .map_err(bad)?
        .into_iter()
        .map(|e| Ok((e.slot, e.stack.map(item).transpose()?)))
        .collect()
}

fn item(stack: Stack<'_>) -> Result<Item, Error> {
    let components = if stack.components.is_empty() {
        Compound::new()
    } else {
        nbt::read_unnamed(stack.components)
            .map_err(|_| Error::new("an item's components do not read"))?
    };
    Ok(Item {
        id: stack.item.into(),
        count: stack.count,
        damage: stack.damage,
        components,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Text;

    #[test]
    fn what_is_packed_reads_back() {
        let item = Item::new("minecraft:player_head")
            .count(3)
            .damage(7)
            .name(Text::plain("a").color("red").then(Text::plain("b")))
            .lore(Text::plain("c"))
            .model_data(&["x"])
            .head_of("Ann");
        let mut out = Vec::new();
        pack(&mut out, 4, Some(&item)).unwrap_or_default();
        pack(&mut out, 5, None).unwrap_or_default();
        assert_eq!(unpack(&out).ok(), Some(alloc::vec![(4, item.clone())]));
        assert_eq!(item.name_text().as_deref(), Some("ab"));
    }
}
