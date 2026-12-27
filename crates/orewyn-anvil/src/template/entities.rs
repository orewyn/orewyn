//! The `entities` list of a structure: where each one is, and its NBT.

use super::{compounds, ints, list, triple};
use crate::model::StructureEntity;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

/// The most entities of one structure that are read, so that a small file cannot ask for
/// millions of them.
const MAX_ENTITIES: usize = 4096;

/// The entities of the file, with `Pos` as the list gives it. `None` for an entry that is
/// no entity, or for too many.
pub(super) fn read(root: &NbtCompound) -> Option<Vec<StructureEntity>> {
    if compounds(root.get("entities")).count() > MAX_ENTITIES {
        return None;
    }
    let entities = compounds(root.get("entities")).map(|entry| {
        let Some(Nbt::Compound(nbt)) = entry.get("nbt") else {
            return None;
        };
        let mut nbt = nbt.clone();
        nbt.insert("Pos", entry.get("pos")?.clone());
        Some(StructureEntity {
            block: triple(entry.get("blockPos"))?,
            nbt: encode_to_vec(&nbt),
        })
    });
    entities.collect()
}

/// The list to write. An entity whose NBT does not read is left out.
pub(super) fn write(entities: &[StructureEntity]) -> Nbt {
    let entries = entities.iter().filter_map(|entity| {
        let nbt = NbtCompound::decode_stored(&mut entity.nbt.as_slice()).ok()?;
        let entry = NbtCompound::default()
            .with("pos", nbt.get("Pos")?.clone())
            .with("blockPos", ints(entity.block))
            .with("nbt", Nbt::Compound(nbt));
        Some(Nbt::Compound(entry))
    });
    list(entries.collect())
}
