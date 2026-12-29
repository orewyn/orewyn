//! A chunk of the chunk model as a `level_chunk_with_light` packet.
//!
//! The paletted containers are copied as they are: the chunk model keeps vanilla's palette
//! rules, so nothing is repacked.

use crate::protocol::generated::play::clientbound::LevelChunkWithLight;
use crate::protocol::generated::types::{ChunkData, Heightmap, LightData};
use crate::protocol::{BitSet, PrefixedBytes, PrefixedVec, VarInt, write_varint};
use orewyn_shared::world::{
    BlockRegistry, Chunk, ChunkLight, ChunkSection, HeightmapKind, PalettedContainer, SectionLight,
    WireView,
};

use crate::edge::error::EdgeError;

mod biomes;
pub(crate) use biomes::packet as chunk_biomes;
mod block_entities;
pub(crate) use block_entities::{update as block_entity_update, whole as block_entity_whole};

/// The heightmaps that the vanilla server sends.
const SENT: [HeightmapKind; 3] = [
    HeightmapKind::WorldSurface,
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

/// The bytes of a chunk section in the packet, or a few more: its counts and two containers.
fn wire_len(section: &ChunkSection) -> usize {
    let container = |c: &PalettedContainer| match c.wire() {
        WireView::Single(_) => 6,
        WireView::Indirect { palette, words, .. } => 6 + palette.len() * 3 + words.len() * 8,
        WireView::Direct { words, .. } => 1 + words.len() * 8,
    };
    4 + container(&section.blocks) + container(&section.biomes)
}

/// The block and fluid counts of a chunk section.
fn counts(section: &ChunkSection, reg: Option<&BlockRegistry>) -> (i16, i16) {
    let blocks = &section.blocks;
    let air = blocks.count(|id| reg.map_or(id == 0, |r| r.is_air(id)));
    let fluids = reg.map_or(0, |r| blocks.count(|id| r.is_fluid(id)));
    let signed = |n: usize| i16::try_from(n).unwrap_or(i16::MAX);
    (signed(blocks.len() - air), signed(fluids))
}

/// Sets the bit of section `i` in a mask that has a bit for each section.
fn mark(mask: &mut [u8], i: usize, bit: u8) {
    if let Some(byte) = mask.get_mut(i / 8) {
        *byte |= bit;
    }
}

fn light_part(
    layer: &[SectionLight],
    wanted: impl Fn(usize) -> bool,
) -> Result<(BitSet, BitSet, Vec<PrefixedBytes<2048>>), EdgeError> {
    let (mut set, mut empty) = (
        vec![0u8; layer.len().div_ceil(8)],
        vec![0u8; layer.len().div_ceil(8)],
    );
    let mut data = Vec::new();
    for (i, s) in layer.iter().enumerate().filter(|&(i, _)| wanted(i)) {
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

/// The sky light that is sent: all but the open sky above the terrain. A client takes every
/// chunk section above the highest one it was sent as fully lit, and the vanilla server leaves
/// those out as well. In the overworld they are 16 of 26 layers, 32 kB of a packet.
fn sent_sky(layer: &[SectionLight]) -> &[SectionLight] {
    let open = |s: &SectionLight| matches!(s, SectionLight::Uniform(15));
    let sent = layer
        .iter()
        .rposition(|s| !open(s))
        .map_or(0, |last| last + 1);
    layer.get(..sent).unwrap_or(layer)
}

/// The light of a light update: the layers whose bits are set in the masks, the open sky as
/// well, because a client keeps what it holds for a layer that is left out. A dimension without
/// sky light sends neither sky mask, as the vanilla server does.
pub(crate) fn changed_light(
    light: &ChunkLight,
    sky_light: bool,
    (sky_mask, block_mask): (u64, u64),
) -> Result<LightData, EdgeError> {
    let sky: &[SectionLight] = if sky_light { &light.sky } else { &[] };
    let set = |mask: u64| move |i: usize| i < 64 && mask & (1 << i) != 0;
    layers((sky, set(sky_mask)), (&light.block, set(block_mask)))
}

fn layers(
    (sky_layer, sky_wanted): (&[SectionLight], impl Fn(usize) -> bool),
    (block_layer, block_wanted): (&[SectionLight], impl Fn(usize) -> bool),
) -> Result<LightData, EdgeError> {
    let (sky, sky_empty, sky_data) = light_part(sky_layer, sky_wanted)?;
    let (block, block_empty, block_data) = light_part(block_layer, block_wanted)?;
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

/// The packet for a chunk. `reg` gives the block counts of the chunk sections and the types of
/// the block entities; without it only state 0 is air, no state is a fluid and no block entity
/// is sent.
///
/// # Errors
///
/// Fails if a part is longer than the packet allows.
pub fn level_chunk(
    chunk: &Chunk,
    reg: Option<&BlockRegistry>,
) -> Result<LevelChunkWithLight, EdgeError> {
    let mut sections = Vec::with_capacity(chunk.sections.iter().map(wire_len).sum());
    for s in &chunk.sections {
        let (solid, fluids) = counts(s, reg);
        sections.extend(solid.to_be_bytes());
        sections.extend(fluids.to_be_bytes());
        write_container(&mut sections, &s.blocks);
        write_container(&mut sections, &s.biomes);
    }
    let sky: &[SectionLight] = if chunk.dimension.sky_light {
        sent_sky(&chunk.light.sky)
    } else {
        &[]
    };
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
            block_entities: PrefixedVec::new(block_entities::list(chunk, reg))
                .map_err(|_| bad("block entities"))?,
        },
        light: layers((sky, |_| true), (&chunk.light.block, |_| true))?,
    })
}

/// The payload of the packet for a chunk: the packet ID and the body, as [`level_chunk`]
/// builds it. Framing and compression are the connection's.
///
/// # Errors
///
/// Fails if a part is longer than the packet allows.
pub fn chunk_payload(chunk: &Chunk, reg: Option<&BlockRegistry>) -> Result<Vec<u8>, EdgeError> {
    let packet = level_chunk(chunk, reg)?;
    let light = packet.light.sky_updates.len() + packet.light.block_updates.len();
    // The chunk sections and the light are all but a few hundred bytes of the packet.
    let mut payload = Vec::with_capacity(packet.chunk.sections.len() + light * 2051 + 1024);
    crate::edge::io::payload_into(&mut payload, &packet);
    Ok(payload)
}

#[cfg(test)]
mod tests;
