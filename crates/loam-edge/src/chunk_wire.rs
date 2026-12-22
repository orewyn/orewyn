//! A chunk of the chunk model as a `level_chunk_with_light` packet.
//!
//! The paletted containers are copied as they are: the chunk model keeps vanilla's palette
//! rules, so nothing is repacked.

use loam_protocol::generated::play::clientbound::LevelChunkWithLight;
use loam_protocol::generated::types::{ChunkData, Heightmap, LightData};
use loam_protocol::{BitSet, PrefixedBytes, PrefixedVec, VarInt, write_varint};
use loam_world::{
    BlockRegistry, Chunk, ChunkLight, ChunkSection, HeightmapKind, PalettedContainer, SectionLight,
    WireView,
};

use crate::error::EdgeError;

/// The heightmaps that the client reads: the others only matter during generation.
const SENT: [HeightmapKind; 4] = [
    HeightmapKind::WorldSurface,
    HeightmapKind::OceanFloor,
    HeightmapKind::MotionBlocking,
    HeightmapKind::MotionBlockingNoLeaves,
];

fn bad(what: &str) -> EdgeError {
    EdgeError::Setup(format!("chunk packet: {what}"))
}

/// Writes one paletted container: bits, palette, then the packed words with no length.
pub(crate) fn write_container(out: &mut Vec<u8>, c: &PalettedContainer) {
    let words = |out: &mut Vec<u8>, w: &[u64]| w.iter().for_each(|v| out.extend(v.to_be_bytes()));
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    match c.wire() {
        WireView::Single(v) => {
            out.push(0);
            write_varint(out, i32::try_from(v).unwrap_or(0));
        }
        WireView::Indirect {
            bits,
            palette,
            words: w,
        } => {
            out.push(bits);
            write_varint(out, count(palette.len()));
            for p in palette {
                write_varint(out, i32::try_from(*p).unwrap_or(0));
            }
            words(out, w);
        }
        WireView::Direct { bits, words: w } => {
            out.push(bits);
            words(out, w);
        }
    }
}

fn is_fluid(reg: &BlockRegistry, id: u32) -> bool {
    let Some(info) = reg.state(id) else {
        return false;
    };
    let name = reg.block_name(id).unwrap_or("");
    name == "minecraft:water"
        || name == "minecraft:lava"
        || info
            .properties
            .iter()
            .any(|(k, v)| k == "waterlogged" && v == "true")
}

fn counts(section: &ChunkSection, reg: Option<&BlockRegistry>) -> (i16, i16) {
    let air = |id: u32| reg.map_or(id == 0, |r| r.is_air(id));
    let fluid = |id: u32| reg.is_some_and(|r| is_fluid(r, id));
    let (mut solid, mut fluids) = (0i16, 0i16);
    for i in 0..4096 {
        let id = section.blocks.get(i);
        solid += i16::from(!air(id));
        fluids += i16::from(fluid(id));
    }
    (solid, fluids)
}

/// Sets the bit of section `i` in a mask that has a bit for each section.
fn mark(mask: &mut [u8], i: usize, bit: u8) {
    if let Some(byte) = mask.get_mut(i / 8) {
        *byte |= bit;
    }
}

fn light_part(
    layer: &[SectionLight],
) -> Result<(BitSet, BitSet, Vec<PrefixedBytes<2048>>), EdgeError> {
    let (mut set, mut empty) = (
        vec![0u8; layer.len().div_ceil(8)],
        vec![0u8; layer.len().div_ceil(8)],
    );
    let mut data = Vec::new();
    for (i, s) in layer.iter().enumerate() {
        let bit = 1u8 << (i % 8);
        let bytes = match s {
            SectionLight::Unlit => continue,
            SectionLight::Uniform(0) => {
                mark(&mut empty, i, bit);
                continue;
            }
            SectionLight::Uniform(l) => vec![(*l & 15) | ((*l & 15) << 4); 2048],
            SectionLight::Data(d) => d.to_vec(),
        };
        mark(&mut set, i, bit);
        data.push(PrefixedBytes::new(bytes).map_err(|_| bad("light bytes"))?);
    }
    let mask = |b| BitSet::from_bytes(b).map_err(|_| bad("light mask"));
    Ok((mask(set)?, mask(empty)?, data))
}

/// A dimension without sky light sends neither sky mask, as the vanilla server does.
fn light_data(light: &ChunkLight, sky_light: bool) -> Result<LightData, EdgeError> {
    let sky_layer: &[SectionLight] = if sky_light { &light.sky } else { &[] };
    let (sky, sky_empty, sky_data) = light_part(sky_layer)?;
    let (block, block_empty, block_data) = light_part(&light.block)?;
    let list = |v| PrefixedVec::new(v).map_err(|_| bad("light sections"));
    Ok(LightData {
        sky_y_mask: sky,
        block_y_mask: block,
        empty_sky_y_mask: sky_empty,
        empty_block_y_mask: block_empty,
        sky_updates: list(sky_data)?,
        block_updates: list(block_data)?,
    })
}

/// The packet for a chunk. `reg` gives the block counts of the chunk sections; without it only
/// state 0 is air and no state is a fluid.
///
/// `ponytail:` block entities are not sent. Upgrade path: map the NBT `id` to the block entity
/// type registry.
///
/// # Errors
///
/// Fails if a part is longer than the packet allows.
pub fn level_chunk(
    chunk: &Chunk,
    reg: Option<&BlockRegistry>,
) -> Result<LevelChunkWithLight, EdgeError> {
    let mut sections = Vec::new();
    for s in &chunk.sections {
        let (solid, fluids) = counts(s, reg);
        sections.extend(solid.to_be_bytes());
        sections.extend(fluids.to_be_bytes());
        write_container(&mut sections, &s.blocks);
        write_container(&mut sections, &s.biomes);
    }
    let mut maps = Vec::new();
    for kind in SENT {
        if let Some(words) = chunk.heightmaps.pack(kind, chunk.dimension.height) {
            maps.push(Heightmap {
                kind: VarInt(i32::from(kind as u8)),
                data: PrefixedVec::new(words.into_iter().map(u64::cast_signed).collect())
                    .map_err(|_| bad("heightmap"))?,
            });
        }
    }
    Ok(LevelChunkWithLight {
        x: chunk.pos.x,
        z: chunk.pos.z,
        chunk: ChunkData {
            heightmaps: PrefixedVec::new(maps).map_err(|_| bad("heightmaps"))?,
            sections: PrefixedBytes::new(sections).map_err(|_| bad("sections"))?,
            block_entities: PrefixedVec::empty(),
        },
        light: light_data(&chunk.light, chunk.dimension.sky_light)?,
    })
}
