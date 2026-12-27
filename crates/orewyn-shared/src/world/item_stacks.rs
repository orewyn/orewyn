//! The bytes that carry item stacks between a plugin and the instance (`host:inventory`,
//! `host:menus`): one entry after another. An entry is the slot (one byte), the count (one byte)
//! and the item's name (one byte of length, then the bytes). Then come the damage (four bytes,
//! little-endian) and the other changed components as network NBT. The components are four bytes of
//! length, then the compound. The length is 0 for none. A count of 0 is an empty slot and ends the
//! entry.

use crate::world::prelude::Vec;

/// One entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<'a> {
    /// The slot.
    pub slot: u8,
    /// The stack. `None` is for an empty slot.
    pub stack: Option<Stack<'a>>,
}

/// The stack of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stack<'a> {
    /// How many, at least 1.
    pub count: u8,
    /// The item's name, such as `minecraft:stone`.
    pub item: &'a str,
    /// The `damage` component.
    pub damage: u32,
    /// The other changed components. It is empty for none.
    pub components: &'a [u8],
}

/// The bytes are not a list of entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the items are cut short or malformed")]
pub struct BadItems;

/// Appends one entry. A name longer than 255 bytes, which no item has, is written empty.
pub fn write(out: &mut Vec<u8>, entry: &Entry<'_>) {
    let Some(stack) = entry.stack else {
        out.extend([entry.slot, 0]);
        return;
    };
    let name = u8::try_from(stack.item.len()).map_or("", |_| stack.item);
    out.extend([
        entry.slot,
        stack.count,
        u8::try_from(name.len()).unwrap_or(0),
    ]);
    out.extend(name.as_bytes());
    out.extend(stack.damage.to_le_bytes());
    let len = u32::try_from(stack.components.len()).unwrap_or(u32::MAX);
    out.extend(len.to_le_bytes());
    out.extend(stack.components);
}

fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Result<&'a [u8], BadItems> {
    let (head, rest) = bytes.split_at_checked(n).ok_or(BadItems)?;
    *bytes = rest;
    Ok(head)
}

fn word(bytes: &mut &[u8]) -> Result<u32, BadItems> {
    let (head, rest) = bytes.split_first_chunk().ok_or(BadItems)?;
    *bytes = rest;
    Ok(u32::from_le_bytes(*head))
}

fn entry<'a>(bytes: &mut &'a [u8]) -> Result<Entry<'a>, BadItems> {
    let &[slot, count] = take(bytes, 2)? else {
        return Err(BadItems);
    };
    if count == 0 {
        return Ok(Entry { slot, stack: None });
    }
    let len = take(bytes, 1)?.first().copied().ok_or(BadItems)?;
    let item = core::str::from_utf8(take(bytes, len.into())?).map_err(|_| BadItems)?;
    let damage = word(bytes)?;
    let len = usize::try_from(word(bytes)?).map_err(|_| BadItems)?;
    let components = take(bytes, len)?;
    let stack = Stack {
        count,
        item,
        damage,
        components,
    };
    Ok(Entry {
        slot,
        stack: Some(stack),
    })
}

/// Reads every entry.
///
/// # Errors
///
/// [`BadItems`] for bytes that end inside an entry or name no item.
pub fn read(mut bytes: &[u8]) -> Result<Vec<Entry<'_>>, BadItems> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        out.push(entry(&mut bytes)?);
    }
    Ok(out)
}
