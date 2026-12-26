//! The spawn overrides of structures: inside their bounds, their lists replace those of the
//! biome, as `ChunkGenerator.getMobsAt` and `NaturalSpawner.mobsAt` have it.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::spawning::{ChunkBounds, StructureBounds};

use super::Category;
use super::biomes::entries;
use super::data::{Entry, Kind, read};
use super::error::SpawnDataError;
use crate::wire::codec::Decode;
use crate::wire::{Nbt, NbtCompound};

/// `Structure.adjustBoundingBox`: a structure that shapes the terrain reaches this much
/// farther than its pieces.
const ADAPTATION_REACH: i32 = 12;

/// The one structure with a rule of its own: its list holds on nether bricks anywhere within
/// its bounds, not only within a piece.
pub(super) const FORTRESS: &str = "minecraft:fortress";

/// What one structure says of one category.
#[derive(Debug)]
pub(super) struct Override {
    /// Whether it holds within the pieces only, not within the whole bounds.
    piece: bool,
    pub list: Vec<Entry>,
}

/// The overrides of one structure.
#[derive(Debug)]
pub(super) struct Structure {
    /// How far the bounds reach past the pieces.
    reach: i32,
    categories: BTreeMap<&'static str, Override>,
}

impl Structure {
    /// The override of a category, if the structure has one.
    pub(super) fn of(&self, category: Category) -> Option<&Override> {
        self.categories.get(category.name())
    }

    /// Whether `pos` is within the box around all pieces.
    pub(super) fn bounds_hold(&self, start: &StructureBounds, pos: [i32; 3]) -> bool {
        let mut pieces = start.pieces.iter();
        let Some(first) = pieces.next() else {
            return false;
        };
        let all = pieces.fold(*first, |a, b| {
            std::array::from_fn(|i| {
                if i < 3 {
                    a[i].min(b[i])
                } else {
                    a[i].max(b[i])
                }
            })
        });
        holds(&all, pos, self.reach)
    }

    /// Whether an override holds at `pos`.
    pub(super) fn covers(&self, over: &Override, start: &StructureBounds, pos: [i32; 3]) -> bool {
        self.bounds_hold(start, pos)
            && (!over.piece || start.pieces.iter().any(|p| holds(p, pos, 0)))
    }
}

pub(super) fn holds(b: &[i32; 6], pos: [i32; 3], reach: i32) -> bool {
    (0..3).all(|i| (b[i] - reach..=b[i + 3] + reach).contains(&pos[i]))
}

/// The structures of the data that have spawn overrides, by name.
pub(super) fn load(
    minecraft: &Path,
    kinds: &[Kind],
) -> Result<BTreeMap<String, Structure>, SpawnDataError> {
    let folder = minecraft.join("worldgen/structure");
    let read_error = |source| SpawnDataError::Read {
        path: folder.clone(),
        source,
    };
    let mut out = BTreeMap::new();
    for file in std::fs::read_dir(&folder).map_err(read_error)? {
        let path = file.map_err(read_error)?.path();
        let json = read(&path)?;
        let mut categories = BTreeMap::new();
        for category in Category::ALL {
            let over = &json["spawn_overrides"][category.name()];
            if over.is_null() {
                continue;
            }
            let list = entries(&path, &over["spawns"], kinds)?;
            let piece = over["bounding_box"] == "piece";
            categories.insert(category.name(), Override { piece, list });
        }
        let Some(name) = path.file_stem().filter(|_| !categories.is_empty()) else {
            continue;
        };
        let adapted = json["terrain_adaptation"]
            .as_str()
            .is_some_and(|a| a != "none");
        let reach = if adapted { ADAPTATION_REACH } else { 0 };
        let id = format!("minecraft:{}", name.to_string_lossy());
        out.insert(id, Structure { reach, categories });
    }
    Ok(out)
}

/// The `structures` key of a chunk as vanilla writes it. A chunk without one, or with one
/// that is not understood, has no structures.
pub(super) fn decode(opaque: &[u8]) -> ChunkBounds {
    let mut input = opaque;
    let Ok(chunk) = NbtCompound::decode(&mut input) else {
        return ChunkBounds::default();
    };
    let Some(Nbt::Compound(structures)) = chunk.get("structures") else {
        return ChunkBounds::default();
    };
    let mut out = ChunkBounds::default();
    if let Some(Nbt::Compound(starts)) = structures.get("starts") {
        out.starts = starts.iter().filter_map(|(id, s)| start(id, s)).collect();
    }
    if let Some(Nbt::Compound(references)) = structures.get("References") {
        for (id, chunks) in references.iter() {
            let Nbt::LongArray(chunks) = chunks else {
                continue;
            };
            let chunks = chunks.iter().map(|&at| unpack(at)).collect();
            out.references.push((id.to_owned(), chunks));
        }
    }
    out
}

/// `ChunkPos.unpack`: x in the low half, z in the high one.
fn unpack(packed: i64) -> ChunkPos {
    let bytes = packed.to_le_bytes();
    let (halves, _) = bytes.as_chunks::<4>();
    let half = |i: usize| halves.get(i).map_or(0, |&h| i32::from_le_bytes(h));
    ChunkPos {
        x: half(0),
        z: half(1),
    }
}

fn start(id: &str, start: &Nbt) -> Option<Arc<StructureBounds>> {
    let Nbt::Compound(start) = start else {
        return None;
    };
    let Some(Nbt::List(children)) = start.get("Children") else {
        return None;
    };
    let pieces = children
        .items()
        .iter()
        .filter_map(|piece| {
            let Nbt::Compound(piece) = piece else {
                return None;
            };
            match piece.get("BB") {
                Some(Nbt::IntArray(b)) => <[i32; 6]>::try_from(b.as_slice()).ok(),
                _ => None,
            }
        })
        .collect();
    Some(Arc::new(StructureBounds {
        id: id.to_owned(),
        pieces,
    }))
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::ChunkPos;
    use orewyn_shared::world::spawning::ChunkBounds;

    use super::decode;
    use crate::storage::anvil::structures_opaque;
    use orewyn_shared::world::structures::ChunkStructures;

    #[test]
    fn references_keep_their_chunks_and_junk_has_no_structures() {
        let data = ChunkStructures {
            starts: Vec::new(),
            references: vec![("minecraft:fortress".to_owned(), vec![(-3, 7)])],
        };
        let read = decode(&structures_opaque(&data));
        assert_eq!(read.references[0].1, [ChunkPos { x: -3, z: 7 }]);
        assert_eq!(decode(b"junk"), ChunkBounds::default());
    }
}
