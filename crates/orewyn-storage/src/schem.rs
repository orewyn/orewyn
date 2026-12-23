//! A box of a world as a Sponge schematic. The format is `orewyn_satchel::schematic`; this
//! reads the blocks and block entities out of stored chunks.

use std::collections::BTreeMap;

use orewyn_protocol::{Nbt, NbtCompound};
use orewyn_satchel::schematic::{BlockEntity, Schematic};
use orewyn_world::provider::WorldStorage;
use orewyn_world::{BlockRegistry, Chunk, ChunkPos};

/// Why a schematic was not made.
#[derive(Debug, thiserror::Error)]
pub enum SchemError {
    /// The source failed.
    #[error("reading the world: {0}")]
    Source(String),
    /// The box or its data does not fit a schematic.
    #[error("writing the schematic: {0}")]
    Schematic(#[from] orewyn_satchel::schematic::Error),
    /// A side of the box is longer than a schematic can say.
    #[error("a side of a schematic is at most 65535 blocks")]
    TooWide,
}

/// The most chunks that a box can touch.
const MAX_CHUNKS: i64 = 16_384;

/// The gzip-compressed schematic of the box from `min` to `max`, both corners included, of
/// the open `world` of `source`. Blocks of chunks that the world does not hold are air.
///
/// # Errors
///
/// The source cannot be read, or the box is too large for a schematic.
pub fn schematic(
    source: &dyn WorldStorage,
    world: &str,
    (min, max): ([i32; 3], [i32; 3]),
    blocks: &BlockRegistry,
    data_version: i32,
) -> Result<Vec<u8>, SchemError> {
    let side = |i: usize| u16::try_from(i64::from(max[i]) - i64::from(min[i]) + 1);
    let (Ok(width), Ok(height), Ok(length)) = (side(0), side(1), side(2)) else {
        return Err(SchemError::TooWide);
    };
    let volume = u64::from(width) * u64::from(height) * u64::from(length);
    if volume > orewyn_satchel::shapes::MAX_VOLUME {
        return Err(orewyn_satchel::schematic::Error::TooLarge.into());
    }
    let chunks = load(source, world, min, max)?;
    let at = |x: u16, y: u16, z: u16| {
        let [x, y, z] = [
            min[0] + i32::from(x),
            min[1] + i32::from(y),
            min[2] + i32::from(z),
        ];
        chunks
            .get(&ChunkPos::of_block(x, z))
            .and_then(|c| c.block(x, y, z))
    };
    let mut names: BTreeMap<u32, String> = BTreeMap::new();
    for section in chunks.values().flat_map(|c| &c.sections) {
        for i in 0..section.blocks.len() {
            let state = section.blocks.get(i);
            names
                .entry(state)
                .or_insert_with(|| blocks.state_string(state).unwrap_or_else(air));
        }
    }
    let air_name = air();
    let mut out = Schematic::from_fn([width, height, length], data_version, |x, y, z| {
        at(x, y, z)
            .and_then(|state| names.get(&state))
            .unwrap_or(&air_name)
    })?;
    out.block_entities = block_entities(&chunks, min, max);
    Ok(out.write()?)
}

fn air() -> String {
    "minecraft:air".to_owned()
}

fn load(
    source: &dyn WorldStorage,
    world: &str,
    min: [i32; 3],
    max: [i32; 3],
) -> Result<BTreeMap<ChunkPos, Chunk>, SchemError> {
    let (first, last) = (
        ChunkPos::of_block(min[0], min[2]),
        ChunkPos::of_block(max[0], max[2]),
    );
    let across = |a: i32, b: i32| i64::from(b) - i64::from(a) + 1;
    if across(first.x, last.x).saturating_mul(across(first.z, last.z)) > MAX_CHUNKS {
        return Err(SchemError::TooWide);
    }
    let wanted: Vec<ChunkPos> = (first.z..=last.z)
        .flat_map(|z| (first.x..=last.x).map(move |x| ChunkPos { x, z }))
        .collect();
    let loaded = source.load(world, &wanted).map_err(SchemError::Source)?;
    Ok(loaded.into_iter().flatten().map(|c| (c.pos, c)).collect())
}

/// The block entities inside the box, at their places from `min`. One whose data names no
/// type is left out.
fn block_entities(
    chunks: &BTreeMap<ChunkPos, Chunk>,
    min: [i32; 3],
    max: [i32; 3],
) -> Vec<BlockEntity> {
    let inside = |p: [i32; 3]| (0..3).all(|i| (min[i]..=max[i]).contains(&p[i]));
    chunks
        .values()
        .flat_map(|c| c.block_entities.values())
        .filter(|e| inside([e.pos.x, e.pos.y, e.pos.z]))
        .filter_map(|e| {
            let data = NbtCompound::decode_stored(&mut e.nbt.as_slice()).ok()?;
            let Some(Nbt::String(id)) = data.get("id") else {
                return None;
            };
            Some(BlockEntity {
                pos: [e.pos.x - min[0], e.pos.y - min[1], e.pos.z - min[2]],
                id: id.clone(),
                data: e.nbt.clone(),
            })
        })
        .collect()
}
