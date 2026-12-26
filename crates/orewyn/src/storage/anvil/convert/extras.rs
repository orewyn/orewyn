//! Heightmaps, block entities and the opaque part of a chunk.

use std::collections::BTreeMap;

use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::{BlockEntity, BlockPos, Dimension, HeightmapKind, Heightmaps};

use super::bad;
use crate::storage::anvil::error::AnvilError;

/// The keys of a chunk that the model holds. Every other key is opaque.
pub const MODELLED: [&str; 12] = [
    "xPos",
    "yPos",
    "zPos",
    "DataVersion",
    "status",
    "sections",
    "Heightmaps",
    "block_entities",
    "isLightOn",
    "block_ticks",
    "fluid_ticks",
    "orewyn:data",
];

pub fn read_heightmaps(
    nbt: Option<&Nbt>,
    dimension: Dimension,
    what: &str,
) -> Result<Heightmaps, AnvilError> {
    let mut out = Heightmaps::default();
    let Some(maps) = nbt.and_then(Nbt::as_compound) else {
        return Ok(out);
    };
    for kind in HeightmapKind::ALL {
        if let Some(Nbt::LongArray(words)) = maps.get(kind.name()) {
            let words = words.iter().map(|w| w.cast_unsigned()).collect();
            out.unpack(kind, dimension.height, words)
                .map_err(|e| bad(what, format!("heightmap {}: {e}", kind.name())))?;
        }
    }
    Ok(out)
}

pub fn write_heightmaps(maps: &Heightmaps, dimension: Dimension) -> NbtCompound {
    let mut out = NbtCompound::new();
    for kind in HeightmapKind::ALL {
        if let Some(words) = maps.pack(kind, dimension.height) {
            let words = words.into_iter().map(u64::cast_signed).collect();
            out.insert(kind.name(), Nbt::LongArray(words));
        }
    }
    out
}

pub fn read_block_entities(
    list: Option<&Nbt>,
    what: &str,
) -> Result<BTreeMap<BlockPos, BlockEntity>, AnvilError> {
    let mut out = BTreeMap::new();
    let Some(Nbt::List(list)) = list else {
        return Ok(out);
    };
    for item in list.items() {
        let c = item
            .as_compound()
            .ok_or_else(|| bad(what, "a block entity is not a compound"))?;
        let axis = |name: &str| match c.get(name) {
            Some(Nbt::Int(v)) => Ok(*v),
            _ => Err(bad(what, format!("a block entity has no {name}"))),
        };
        let pos = BlockPos {
            x: axis("x")?,
            y: axis("y")?,
            z: axis("z")?,
        };
        let rest = filtered(c, |k| !["x", "y", "z"].contains(&k));
        out.insert(
            pos,
            BlockEntity {
                pos,
                nbt: encode_to_vec(&rest),
            },
        );
    }
    Ok(out)
}

pub fn write_block_entities(
    entities: &BTreeMap<BlockPos, BlockEntity>,
    what: &str,
) -> Result<Nbt, AnvilError> {
    let mut items = Vec::new();
    for (pos, entity) in entities {
        let mut input = entity.nbt.as_slice();
        let mut c = NbtCompound::decode_stored(&mut input)
            .map_err(|e| bad(what, format!("a block entity's NBT: {e}")))?;
        c.insert("x", Nbt::Int(pos.x));
        c.insert("y", Nbt::Int(pos.y));
        c.insert("z", Nbt::Int(pos.z));
        items.push(Nbt::Compound(c));
    }
    NbtList::new(items)
        .map(Nbt::List)
        .map_err(|e| bad(what, e.to_string()))
}

/// The keys the model does not hold, as network NBT; empty for none. `done` is one
/// more key to leave out, for work that reading the chunk has finished.
pub fn read_opaque(chunk: &NbtCompound, done: Option<&str>) -> Vec<u8> {
    let rest = filtered(chunk, |k| !MODELLED.contains(&k) && done != Some(k));
    if rest.iter().next().is_none() {
        Vec::new()
    } else {
        encode_to_vec(&rest)
    }
}

/// Puts the opaque keys back into `out`.
pub fn write_opaque(opaque: &[u8], out: &mut NbtCompound, what: &str) -> Result<(), AnvilError> {
    if opaque.is_empty() {
        return Ok(());
    }
    let mut input = opaque;
    let rest = NbtCompound::decode_stored(&mut input)
        .map_err(|e| bad(what, format!("the opaque part: {e}")))?;
    out.extend(rest.into_entries());
    Ok(())
}

/// The entries of `c` whose name `keep` accepts.
fn filtered(c: &NbtCompound, keep: impl Fn(&str) -> bool) -> NbtCompound {
    let mut out = NbtCompound::new();
    let kept = c.iter().filter(|(k, _)| keep(k));
    out.extend(kept.map(|(k, v)| (k.to_owned(), v.clone())));
    out
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// As many names as a region file holds: a search along the entries for each takes
    /// minutes (#1828).
    #[test]
    fn a_compound_of_many_keys_is_read_and_written_at_once() {
        let mut chunk = NbtCompound::new();
        chunk.extend((0..300_000).map(|i| (format!("mod:{i}"), Nbt::Int(i))));
        let started = Instant::now();
        let opaque = read_opaque(&chunk, None);
        let mut out = NbtCompound::new().with("mod:7", Nbt::Int(-1));
        write_opaque(&opaque, &mut out, "a chunk").unwrap();
        assert!(started.elapsed() < Duration::from_secs(30), "{started:?}");
        assert_eq!(out.iter().count(), 300_000);
        assert_eq!(out.get("mod:7"), Some(&Nbt::Int(7)));
    }
}
