//! The NBT of a chest with items, as vanilla stores it: a chunk keeps block entity data as
//! network NBT, an unnamed root compound.
//!
//! `ponytail:` only what a chest needs. Upgrade path: an NBT writer in `orewyn::satchel` when a second
//! plugin needs one.

use alloc::vec::Vec;

/// An item and how many of it, in the chest slot of its place in the list.
pub type Stack = (&'static str, i32);

const END: u8 = 0;
const BYTE: u8 = 1;
const INT: u8 = 3;
const STRING: u8 = 8;
const LIST: u8 = 9;
const COMPOUND: u8 = 10;

fn text(out: &mut Vec<u8>, s: &str) {
    // Names and item IDs are short constants of this plugin.
    out.extend(u16::try_from(s.len()).unwrap_or(0).to_be_bytes());
    out.extend(s.as_bytes());
}

fn tag(out: &mut Vec<u8>, kind: u8, name: &str) {
    out.push(kind);
    text(out, name);
}

/// The data of a chest block entity that holds `items`.
pub fn nbt(items: &[Stack]) -> Vec<u8> {
    let mut out = Vec::from([COMPOUND]);
    tag(&mut out, STRING, "id");
    text(&mut out, "minecraft:chest");
    tag(&mut out, LIST, "Items");
    out.push(COMPOUND);
    out.extend(i32::try_from(items.len()).unwrap_or(0).to_be_bytes());
    for (slot, (id, count)) in (0u8..).zip(items) {
        tag(&mut out, BYTE, "Slot");
        out.push(slot);
        tag(&mut out, STRING, "id");
        text(&mut out, id);
        tag(&mut out, INT, "count");
        out.extend(count.to_be_bytes());
        out.push(END);
    }
    out.push(END);
    out
}
