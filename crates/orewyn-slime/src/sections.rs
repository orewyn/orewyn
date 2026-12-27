//! The sections of a chunk: two compounds and the light, which each version lays out.

use orewyn_model::wire::{Nbt, NbtCompound};
use orewyn_shared::world::LIGHT_BYTES;

use super::chunk::{Layout, Light, list};
use super::cursor::Cursor;

/// One section as a file holds it.
pub(super) struct Section<'a> {
    pub light: Light<'a>,
    pub blocks: NbtCompound,
    pub biomes: NbtCompound,
}

/// The two compounds of a section, which follow each other in every version.
pub(super) fn read_palettes(input: &mut Cursor<'_>) -> Result<(NbtCompound, NbtCompound), String> {
    let mut part = |name: &str| {
        input
            .compound(name)?
            .ok_or_else(|| format!("a section has no {name}"))
    };
    Ok((part("block states")?, part("biomes")?))
}

pub(super) fn read_sections<'a>(
    input: &mut Cursor<'a>,
    count: usize,
    min: i32,
    layout: &Layout,
) -> Result<Vec<Section<'a>>, String> {
    (min..)
        .take(count)
        .map(|_| {
            let light = (layout.light)(input)?;
            let (blocks, biomes) = read_palettes(input)?;
            Ok(Section {
                light,
                blocks,
                biomes,
            })
        })
        .collect()
}

/// Puts the sections, from `min` up, and what their light says into the chunk.
pub(super) fn add_sections(
    nbt: &mut NbtCompound,
    sections: Vec<Section<'_>>,
    min: i32,
) -> Result<(), String> {
    let count = sections.len();
    let (mut lit, mut sky) = (false, false);
    let mut items = Vec::with_capacity(count);
    for (y, found) in (min..).zip(sections) {
        let y = i8::try_from(y).map_err(|_| "the dimension is too high".to_owned())?;
        let mut section = NbtCompound::new().with("Y", Nbt::Byte(y));
        let [sky_light, block_light] = found.light;
        for (bytes, key) in [(sky_light, "SkyLight"), (block_light, "BlockLight")] {
            if let Some(bytes) = bytes {
                let bytes = bytes.iter().map(|b| b.cast_signed()).collect();
                section.insert(key, Nbt::ByteArray(bytes));
            }
        }
        lit |= sky_light.is_some() || block_light.is_some();
        sky |= sky_light.is_some();
        section.insert("block_states", Nbt::Compound(found.blocks));
        section.insert("biomes", Nbt::Compound(found.biomes));
        items.push(Nbt::Compound(section));
    }
    nbt.insert("sections", list(items)?);
    if lit {
        nbt.insert("isLightOn", Nbt::Byte(1));
        if sky {
            add_sky_above(nbt, min, count)?;
        }
    }
    Ok(())
}

/// The layer above the build height has no place in the file: it is open sky.
fn add_sky_above(nbt: &mut NbtCompound, min: i32, count: usize) -> Result<(), String> {
    let y = i32::try_from(count)
        .ok()
        .and_then(|n| i8::try_from(min + n).ok());
    let (Some(y), Some(Nbt::List(sections))) = (y, nbt.remove("sections")) else {
        return Err("the dimension is too high".into());
    };
    let mut items = sections.into_items();
    items.push(Nbt::Compound(
        NbtCompound::new()
            .with("Y", Nbt::Byte(y))
            .with("SkyLight", Nbt::ByteArray(vec![-1; LIGHT_BYTES])),
    ));
    nbt.insert("sections", list(items)?);
    Ok(())
}
