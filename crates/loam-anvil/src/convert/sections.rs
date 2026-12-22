//! The `sections` list: block states, biomes and light for each chunk section.

use loam_protocol::{Nbt, NbtCompound, NbtList};
use loam_world::{Chunk, ChunkLight, ChunkSection, SectionLight};

use super::{ChunkCodec, bad, container, light};
use crate::error::AnvilError;

pub fn read(
    codec: &ChunkCodec,
    list: &[Nbt],
    is_lit: bool,
    what: &str,
) -> Result<(Vec<ChunkSection>, ChunkLight), AnvilError> {
    let reg = &codec.registries;
    let formats = reg.formats();
    let count = codec.dimension.sections();
    let min = codec.dimension.min_y >> 4;
    let air = reg
        .blocks
        .state_id("minecraft:air", &[])
        .ok_or_else(|| bad(what, "the block registry has no minecraft:air"))?;
    let plains = reg
        .biomes
        .id("minecraft:plains")
        .ok_or_else(|| bad(what, "the biome registry has no minecraft:plains"))?;
    let mut sections: Vec<ChunkSection> = (0..count)
        .map(|_| ChunkSection::filled(formats.blocks, air, formats.biomes, plains))
        .collect();
    let mut chunk_light = ChunkLight::unlit(count);
    // The first layer above every layer that has sky light on disk.
    let mut open_sky_from = 0;
    for item in list {
        let c = item
            .as_compound()
            .ok_or_else(|| bad(what, "a chunk section is not a compound"))?;
        let Some(Nbt::Byte(y)) = c.get("Y") else {
            return Err(bad(what, "a chunk section has no Y"));
        };
        // Light has one chunk section below and one above the build height.
        let Ok(slot) = usize::try_from(i32::from(*y) - min + 1) else {
            return Err(bad(
                what,
                format!("chunk section Y={y} is below the dimension"),
            ));
        };
        if slot >= count + 2 {
            return Err(bad(
                what,
                format!("chunk section Y={y} is above the dimension"),
            ));
        }
        chunk_light.sky[slot] = light::read(c.get("SkyLight"), is_lit);
        if c.get("SkyLight").is_some() {
            open_sky_from = open_sky_from.max(slot + 1);
        }
        chunk_light.block[slot] = light::read(c.get("BlockLight"), is_lit);
        if let Some(target) = slot.checked_sub(1).and_then(|i| sections.get_mut(i)) {
            let name = format!("{what}, chunk section {y}");
            let blocks = c.get("block_states").and_then(Nbt::as_compound);
            let biomes = c.get("biomes").and_then(Nbt::as_compound);
            if let (Some(b), Some(m)) = (blocks, biomes) {
                target.blocks = container::read(b, formats.blocks, reg, &name)?;
                target.biomes = container::read(m, formats.biomes, reg, &name)?;
            } else {
                return Err(bad(&name, "block_states or biomes is missing"));
            }
        }
    }
    if is_lit {
        // A lit chunk lists every layer. A section it leaves out has no light.
        for layer in [&mut chunk_light.sky, &mut chunk_light.block] {
            for s in layer.iter_mut().filter(|s| **s == SectionLight::Unlit) {
                *s = SectionLight::Uniform(0);
            }
        }
        // Vanilla writes no sky light for the open sky above the terrain.
        if codec.dimension.sky_light {
            for s in chunk_light.sky.iter_mut().skip(open_sky_from) {
                *s = SectionLight::Uniform(15);
            }
        }
    }
    Ok((sections, chunk_light))
}

pub fn write(codec: &ChunkCodec, chunk: &Chunk, what: &str) -> Result<Nbt, AnvilError> {
    let reg = &codec.registries;
    let min = codec.dimension.min_y >> 4;
    let mut items = Vec::new();
    for slot in 0..chunk.sections.len() + 2 {
        let y = i8::try_from(min + i32::try_from(slot).unwrap_or(0) - 1)
            .map_err(|_| bad(what, "a chunk section is outside the byte range"))?;
        let mut c = NbtCompound::new().with("Y", Nbt::Byte(y));
        let section = slot.checked_sub(1).and_then(|i| chunk.sections.get(i));
        if let Some(section) = section {
            c.insert(
                "block_states",
                Nbt::Compound(container::write(&section.blocks, reg)?),
            );
            c.insert(
                "biomes",
                Nbt::Compound(container::write(&section.biomes, reg)?),
            );
        }
        if let Some(a) = chunk.light.sky.get(slot).and_then(light::write) {
            c.insert("SkyLight", a);
        }
        if let Some(a) = chunk.light.block.get(slot).and_then(light::write) {
            c.insert("BlockLight", a);
        }
        // A light-only chunk section is listed only when it has light.
        if section.is_some() || c.iter().count() > 1 {
            items.push(Nbt::Compound(c));
        }
    }
    NbtList::new(items)
        .map(Nbt::List)
        .map_err(|e| bad(what, e.to_string()))
}
