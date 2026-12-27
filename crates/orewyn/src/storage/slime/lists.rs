//! The block entities and the entities of versions 9 and 10: one compressed list of each for
//! the whole world, whose entries belong to a chunk by their position.

use std::collections::BTreeMap;

use crate::storage::anvil::ENTITIES_KEY;
use crate::wire::{Nbt, NbtCompound};

use super::chunk::list;
use super::cursor::{Cursor, parse};

/// The block entities and the entities of each chunk, by chunk position.
type Parts = BTreeMap<(i32, i32), [Vec<Nbt>; 2]>;

/// What the lists of the world hold.
#[derive(Default)]
pub(super) struct Lists(Parts);

impl Lists {
    pub fn read_block_entities(&mut self, input: &mut Cursor<'_>) -> Result<(), String> {
        read_list(input, "the block entities", "tiles", 0, &mut self.0)
    }

    pub fn read_entities(&mut self, input: &mut Cursor<'_>) -> Result<(), String> {
        read_list(input, "the entities", "entities", 1, &mut self.0)
    }

    /// Moves what stands in the chunk at `x` and `z` into its NBT. What stands in a chunk
    /// that the file does not hold is dropped, as the tool drops it.
    pub fn put(&mut self, x: i32, z: i32, nbt: &mut NbtCompound) -> Result<(), String> {
        let found = self.0.remove(&(x, z)).unwrap_or_default();
        for (items, name) in found.into_iter().zip(["block_entities", ENTITIES_KEY]) {
            if !items.is_empty() {
                nbt.insert(name, list(items)?);
            }
        }
        Ok(())
    }
}

/// A compressed list of the whole world, shared out by the chunk that each entry is in.
fn read_list(
    input: &mut Cursor<'_>,
    what: &str,
    key: &str,
    slot: usize,
    parts: &mut Parts,
) -> Result<(), String> {
    let data = input.zstd(what)?;
    if data.is_empty() {
        return Ok(());
    }
    let Some(Nbt::List(items)) = parse(&data, what)?.remove(key) else {
        return Err(format!("{what} have no list `{key}`"));
    };
    for item in items.into_items() {
        let pos = chunk_of(&item).ok_or_else(|| format!("one of {what} has no position"))?;
        parts.entry(pos).or_default()[slot].push(item);
    }
    Ok(())
}

/// The chunk of a block entity, by `x` and `z`, or of an entity, by `Pos`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a position outside the world matches no chunk"
)]
fn chunk_of(item: &Nbt) -> Option<(i32, i32)> {
    let Nbt::Compound(item) = item else {
        return None;
    };
    if let Some(Nbt::List(pos)) = item.get("Pos") {
        let at = |i| match pos.items().get(i) {
            Some(Nbt::Double(v)) => Some((v.floor() as i32) >> 4),
            _ => None,
        };
        return Some((at(0)?, at(2)?));
    }
    let at = |key| match item.get(key) {
        Some(Nbt::Int(v)) => Some(v >> 4),
        _ => None,
    };
    Some((at("x")?, at("z")?))
}
