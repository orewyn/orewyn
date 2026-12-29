//! Version 9, as `SlimeWorldManager` for 1.18 and 1.19 wrote it: the chunks of a rectangle
//! named by a bit mask, then the block entities and the entities of the whole world, the
//! extra compound and the maps. It holds no `DataVersion`, only a byte for the release.

use orewyn_anvil::ChunkCodec;
use orewyn_model::wire::{Nbt, NbtCompound};
use std::sync::Arc;

use super::chunk::{chunk_nbt, decode, list};
use super::cursor::Cursor;
use super::lists::Lists;
use super::sections::{Section, add_sections, read_palettes};
use super::v12::array as light;
use super::{MAX_CHUNKS, Slime};
use orewyn_storage::WorldImage;

/// The `DataVersion` of the chunks of a release byte. 8 stands for 1.18 and also for the 1.19
/// releases but 1.19.1: the chunks are taken as 1.18.2, as the tool itself upgrades them.
fn data_version(release: u8) -> Result<i32, String> {
    match release {
        8 => Ok(2975),
        9 => Ok(3117),
        1..=7 => Err("the world is from before 1.18, which Orewyn does not read".into()),
        other => Err(format!("unknown world version {other}")),
    }
}

pub(super) fn read(
    slime: &Slime,
    codec: &ChunkCodec,
    input: &mut Cursor<'_>,
) -> Result<WorldImage, String> {
    let data_version = slime.check_version(data_version(input.u8()?)?)?;
    let positions = read_positions(input)?;
    let data = input.zstd("the chunks")?;
    let mut lists = Lists::default();
    lists.read_block_entities(input)?;
    if input.u8()? != 0 {
        lists.read_entities(input)?;
    }
    let user = input.zstd("the world's extra data")?;
    // Maps of items. No world of 1.18 holds one.
    input.zstd("the maps")?;

    let mut chunks = Cursor::new(&data);
    let mut image = WorldImage {
        user,
        ..WorldImage::default()
    };
    for (x, z) in positions {
        let mut nbt = read_chunk(codec, &mut chunks, x, z)?;
        lists.put(x, z, &mut nbt)?;
        let chunk = decode(slime, codec, nbt, data_version)?;
        image.chunks.insert(chunk.pos, Arc::new(chunk));
    }
    chunks.finish()?;
    Ok(image)
}

/// The corner, the size and the bit mask of the chunks, row by row from north to south.
fn read_positions(input: &mut Cursor<'_>) -> Result<Vec<(i32, i32)>, String> {
    let corner = [input.u16()?, input.u16()?].map(|n| i32::from(n.cast_signed()));
    let (width, depth) = (usize::from(input.u16()?), usize::from(input.u16()?));
    let area = width * depth;
    let mask = input.take(area.div_ceil(8))?;
    let mut positions = Vec::new();
    for at in (0..area).filter(|at| mask[at / 8] & (1 << (at % 8)) != 0) {
        if positions.len() == MAX_CHUNKS {
            return Err(format!("the world has more than {MAX_CHUNKS} chunks"));
        }
        let offset = |n: usize| i32::try_from(n).map_err(|_| "the world is too wide".to_owned());
        positions.push((
            corner[0] + offset(at % width)?,
            corner[1] + offset(at / width)?,
        ));
    }
    Ok(positions)
}

/// A section of air, without light.
fn air() -> Result<Section<'static>, String> {
    let palette = |entry| Ok::<_, String>(NbtCompound::new().with("palette", list(vec![entry])?));
    let air = NbtCompound::new().with("Name", Nbt::String("minecraft:air".into()));
    Ok(Section {
        light: [None, None],
        blocks: palette(Nbt::Compound(air))?,
        biomes: palette(Nbt::String("minecraft:plains".into()))?,
    })
}

/// One chunk as Anvil chunk NBT. A section that the file leaves out is air.
fn read_chunk(
    codec: &ChunkCodec,
    input: &mut Cursor<'_>,
    x: i32,
    z: i32,
) -> Result<NbtCompound, String> {
    let heightmaps = input.compound("the heightmaps")?;
    let (min, max) = (input.i32()?, input.i32()?);
    let count = codec.dimension.sections();
    let lowest = codec.dimension.min_y >> 4;
    if min != lowest {
        return Err(format!(
            "chunk ({x}, {z}) is from section {min} to {max}, but the dimension starts at {lowest}"
        ));
    }
    let mut sections: Vec<_> = std::iter::repeat_with(|| None).take(count).collect();
    for _ in 0..input.size(count, "a section count")? {
        let at = input.size(count.saturating_sub(1), "a section index")?;
        let block_light = light(input)?;
        let (blocks, biomes) = read_palettes(input)?;
        let section = Section {
            light: [light(input)?, block_light],
            blocks,
            biomes,
        };
        if sections[at].replace(section).is_some() {
            return Err(format!("chunk ({x}, {z}) has section {at} twice"));
        }
    }
    let mut filled = Vec::with_capacity(count);
    for section in sections {
        filled.push(match section {
            Some(section) => section,
            None => air()?,
        });
    }
    let mut nbt = chunk_nbt(codec, x, z);
    add_sections(&mut nbt, filled, min)?;
    if let Some(maps) = heightmaps {
        nbt.insert("Heightmaps", Nbt::Compound(maps));
    }
    Ok(nbt)
}
