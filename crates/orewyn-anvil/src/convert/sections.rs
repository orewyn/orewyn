//! The `sections` list: block states, biomes and light for each chunk section.

use crate::wire::Nbt;
use orewyn_shared::world::{ChunkLight, ChunkSection, SectionLight};

use super::{ChunkCodec, bad, container, light, noise_biomes};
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
    // How many layers, counted from the bottom, reach the highest light array of the file.
    let mut stored = 0;
    for item in list {
        let c = item
            .as_compound()
            .ok_or_else(|| bad(what, "a chunk section is not a compound"))?;
        // A Byte, but `--forceUpgrade` writes some as an Int; vanilla reads any number.
        let y = match c.get("Y") {
            Some(Nbt::Byte(y)) => i32::from(*y),
            Some(Nbt::Int(y)) => *y,
            _ => return Err(bad(what, "a chunk section has no Y")),
        };
        // Light has one chunk section below and one above the build height.
        let Ok(slot) = usize::try_from(y.saturating_sub(min - 1)) else {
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
        // Vanilla saves no `SkyLight` without sky light; the layer is then all zero.
        let sky = c.get("SkyLight").filter(|_| codec.dimension.sky_light);
        if sky.is_some() || c.get("BlockLight").is_some() {
            stored = stored.max(slot + 1);
        }
        // A lit chunk's missing sky layer stays unlit here: `fill_missing` gives it its level.
        if sky.is_some() || !is_lit {
            chunk_light.sky[slot] = light::read(sky, is_lit);
        }
        chunk_light.block[slot] = light::read(c.get("BlockLight"), is_lit);
        if let Some(target) = slot.checked_sub(1).and_then(|i| sections.get_mut(i)) {
            let name = format!("{what}, chunk section {y}");
            let blocks = c.get("block_states").and_then(Nbt::as_compound);
            let biomes = c.get("biomes").and_then(Nbt::as_compound);
            let coarse = c.get("noise_biomes").and_then(Nbt::as_compound);
            let biomes = match (biomes, coarse) {
                (Some(m), _) => container::read(m, formats.biomes, reg, &name)?,
                (None, Some(m)) => noise_biomes::read(m, formats.biomes, reg, &name)?,
                (None, None) => return Err(bad(&name, "biomes is missing")),
            };
            let blocks = blocks.ok_or_else(|| bad(&name, "block_states is missing"))?;
            target.blocks = container::read(blocks, formats.blocks, reg, &name)?;
            target.biomes = biomes;
        }
    }
    if is_lit {
        let airs: Vec<u32> = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"]
            .iter()
            .filter_map(|name| reg.blocks.state_id(name, &[]))
            .collect();
        // The sections below and above the build height hold no blocks.
        let empty = |slot: usize| {
            slot.checked_sub(1)
                .and_then(|i| sections.get(i))
                .is_none_or(|s| s.non_air(|state| airs.contains(&state)) == 0)
        };
        fill_missing(&mut chunk_light, stored, codec.dimension.sky_light, empty);
    }
    Ok((sections, chunk_light))
}

/// Gives the layers that a lit chunk leaves out their level, as vanilla reads them. Sky light
/// is full above the highest layer that the file stores. Below it, an empty chunk section
/// repeats the bottom layer of the section above (the void of the End is lit this way), and a
/// section with blocks is dark. A missing block light layer is dark.
fn fill_missing(
    light: &mut ChunkLight,
    stored: usize,
    has_sky: bool,
    empty: impl Fn(usize) -> bool,
) {
    // From the top, so that the layer above is already filled.
    for slot in (0..light.sky.len()).rev() {
        let level = if !has_sky {
            SectionLight::Uniform(0)
        } else if slot >= stored {
            SectionLight::Uniform(15)
        } else if light.sky[slot] != SectionLight::Unlit {
            continue;
        } else {
            match light.sky.get(slot + 1) {
                Some(above) if empty(slot) => light::repeat_bottom(above),
                _ => SectionLight::Uniform(0),
            }
        };
        light.sky[slot] = level;
    }
    for s in &mut light.block {
        if *s == SectionLight::Unlit {
            *s = SectionLight::Uniform(0);
        }
    }
}
