//! The big parts of a chunk, written as NBT straight from the model, with no tree and no
//! allocation for what every chunk has.

use orewyn_shared::world::palette::WireView;
use orewyn_shared::world::ticks::SavedTick;
use orewyn_shared::world::{Chunk, Dimension, HeightmapKind, Heightmaps, SectionLight};

use super::{ChunkCodec, bad, light};
use crate::error::AnvilError;
use crate::wire::Nbt;
use crate::wire::nbt::{tag, write_length, write_string};

mod palette;

pub(super) use palette::bits_for;

/// A tag with its type and name.
pub(super) fn value(out: &mut Vec<u8>, name: &str, value: &Nbt) {
    named(out, value.id(), name);
    value.write_payload(out);
}

/// The type and name that a tag starts with.
fn named(out: &mut Vec<u8>, id: u8, name: &str) {
    out.push(id);
    write_string(name, out);
}

/// The start of a list: an empty one has no item type.
fn list(out: &mut Vec<u8>, name: &str, element: u8, len: usize) {
    named(out, tag::LIST, name);
    out.push(if len == 0 { tag::END } else { element });
    write_length(len, out);
}

fn int(out: &mut Vec<u8>, name: &str, v: i32) {
    named(out, tag::INT, name);
    out.extend(v.to_be_bytes());
}

fn longs(out: &mut Vec<u8>, name: &str, words: &[u64]) {
    named(out, tag::LONG_ARRAY, name);
    write_length(words.len(), out);
    for word in words {
        out.extend(word.to_be_bytes());
    }
}

/// The `sections` list: block states, biomes and light of each chunk section, and the light of
/// the one below and the one above.
pub(super) fn sections(
    out: &mut Vec<u8>,
    codec: &ChunkCodec,
    chunk: &Chunk,
    what: &str,
) -> Result<(), AnvilError> {
    let min = codec.dimension.min_y >> 4;
    let sky = |slot: usize| {
        let sky = chunk
            .light
            .sky
            .get(slot)
            .filter(|_| codec.dimension.sky_light);
        sky.filter(|l| light::is_stored(l))
    };
    let block = |slot: usize| chunk.light.block.get(slot).filter(|l| light::is_stored(l));
    let section = |slot: usize| slot.checked_sub(1).and_then(|i| chunk.sections.get(i));
    // A light-only chunk section is listed only when it has light.
    let listed =
        |slot: &usize| section(*slot).is_some() || sky(*slot).is_some() || block(*slot).is_some();
    let slots = 0..chunk.sections.len() + 2;
    list(
        out,
        "sections",
        tag::COMPOUND,
        slots.clone().filter(listed).count(),
    );
    for slot in slots.filter(listed) {
        let y = i8::try_from(min + i32::try_from(slot).unwrap_or(0) - 1)
            .map_err(|_| bad(what, "a chunk section is outside the byte range"))?;
        named(out, tag::BYTE, "Y");
        out.extend(y.to_be_bytes());
        if let Some(section) = section(slot) {
            palette::write(out, "block_states", &section.blocks, &codec.registries)?;
            palette::write(out, "biomes", &section.biomes, &codec.registries)?;
        }
        for (name, light) in [("SkyLight", sky(slot)), ("BlockLight", block(slot))] {
            if let Some(light) = light {
                array(out, name, light);
            }
        }
        out.push(tag::END);
    }
    Ok(())
}

fn array(out: &mut Vec<u8>, name: &str, light: &SectionLight) {
    named(out, tag::BYTE_ARRAY, name);
    write_length(orewyn_shared::world::LIGHT_BYTES, out);
    light::write_bytes(light, out);
}

/// A list of scheduled ticks.
pub(super) fn ticks(out: &mut Vec<u8>, name: &str, ticks: &[SavedTick]) {
    list(out, name, tag::COMPOUND, ticks.len());
    for t in ticks {
        named(out, tag::STRING, "i");
        write_string(&t.name, out);
        int(out, "x", t.pos.x);
        int(out, "y", t.pos.y);
        int(out, "z", t.pos.z);
        int(out, "t", t.delay);
        int(out, "p", i32::from(t.priority.value()));
        out.push(tag::END);
    }
}

pub(super) fn heightmaps(out: &mut Vec<u8>, maps: &Heightmaps, dimension: Dimension) {
    named(out, tag::COMPOUND, "Heightmaps");
    for kind in HeightmapKind::ALL {
        if let Some(words) = maps.pack(kind, dimension.height) {
            longs(out, kind.name(), &words);
        }
    }
    out.push(tag::END);
}
