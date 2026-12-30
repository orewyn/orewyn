//! Chunk packet bytes into the chunk model.

use super::block_entities;
use crate::protocol::generated::play::clientbound::{ChunksBiomes, LevelChunkWithLight};
use orewyn_shared::world::Shared;
use std::sync::Arc;

use crate::protocol::generated::types::LightData;
use crate::protocol::{read_varint, take};
use orewyn_shared::world::palette::from_wire;
use orewyn_shared::world::{
    Chunk, ChunkLight, ChunkPos, ChunkSection, Formats, HeightmapKind, Heightmaps,
    PalettedContainer, SectionLight, Status, Strategy,
};

use super::{ChunkFormat, View};
use crate::tools::testclient::error::ClientError;

fn bad(what: &str) -> ClientError {
    ClientError::Unexpected(format!("chunk: {what}"))
}

fn container(input: &mut &[u8], strategy: Strategy) -> Result<PalettedContainer, ClientError> {
    let bits = *take(input, 1)?.first().ok_or_else(|| bad("no bits"))?;
    // Blocks and biomes both use a palette up to 8 bits (vanilla 26.4.1).
    let indirect = (1..=8).contains(&bits);
    let mut palette = Vec::new();
    if bits == 0 || indirect {
        let n = if bits == 0 { 1 } else { read_varint(input)? };
        for _ in 0..n {
            palette.push(u32::try_from(read_varint(input)?).map_err(|_| bad("palette"))?);
        }
    }
    let words = if bits == 0 {
        0
    } else {
        let per = 64usize
            .checked_div(usize::from(bits))
            .filter(|p| *p > 0)
            .ok_or_else(|| bad("bits per entry"))?;
        strategy.size().div_ceil(per)
    };
    let mut data = Vec::with_capacity(words);
    for _ in 0..words {
        let b = take(input, 8)?;
        data.push(u64::from_be_bytes(b.try_into().map_err(|_| bad("words"))?));
    }
    from_wire(strategy, bits, palette, data).map_err(|e| bad(&e.to_string()))
}

/// The light of a packet. With `open_above`, as a client reads a chunk packet: a chunk
/// section above the highest one with sky light is open sky, fully lit. Without it, as a light
/// update: a chunk section that is not named stays as it is.
pub(super) fn light(data: &LightData, sections: usize, open_above: bool) -> ChunkLight {
    let bit = |m: &crate::protocol::BitSet, i: usize| {
        m.bytes().get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1)
    };
    let layer = |mask: &crate::protocol::BitSet,
                 empty: &crate::protocol::BitSet,
                 updates: &[crate::protocol::PrefixedBytes<2048>],
                 above: SectionLight| {
        let sent = (0..sections + 2).rposition(|i| bit(mask, i) || bit(empty, i));
        let mut next = updates.iter();
        (0..sections + 2)
            .map(|i| {
                if bit(mask, i) {
                    next.next().map_or(SectionLight::Unlit, |b| {
                        let mut a = [0u8; 2048];
                        a.copy_from_slice(&b[..2048.min(b.len())]);
                        SectionLight::Data(Arc::new(a))
                    })
                } else if bit(empty, i) {
                    SectionLight::Uniform(0)
                } else if sent.is_none_or(|last| i > last) {
                    above.clone()
                } else {
                    SectionLight::Unlit
                }
            })
            .collect()
    };
    let open_sky = if open_above {
        SectionLight::Uniform(15)
    } else {
        SectionLight::Unlit
    };
    ChunkLight {
        sky: layer(
            &data.sky_y_mask,
            &data.empty_sky_y_mask,
            &data.sky_updates,
            open_sky,
        ),
        block: layer(
            &data.block_y_mask,
            &data.empty_block_y_mask,
            &data.block_updates,
            SectionLight::Unlit,
        ),
    }
}

/// The chunk of a packed position: x in the low half, z in the high half.
pub(super) fn position(packed: i64) -> ChunkPos {
    let bytes = packed.to_le_bytes();
    let (halves, _) = bytes.as_chunks::<4>();
    let half = |i: usize| i32::from_le_bytes(halves.get(i).copied().unwrap_or_default());
    ChunkPos {
        x: half(0),
        z: half(1),
    }
}

/// Puts the biomes of a `chunks_biomes` packet into the chunks that the client holds.
pub(super) fn biomes(p: &ChunksBiomes, view: &mut View) -> Result<(), ClientError> {
    let strategy = Strategy::Biomes {
        global_bits: view.format.biome_bits,
    };
    for data in p.chunks.iter() {
        let Some(chunk) = view.chunks.get_mut(&position(data.pos)) else {
            continue;
        };
        let mut input = &*data.buffer;
        for section in &mut chunk.sections {
            section.biomes = container(&mut input, strategy)?;
        }
    }
    Ok(())
}

pub(super) fn decode(p: &LevelChunkWithLight, f: ChunkFormat) -> Result<Chunk, ClientError> {
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: f.block_bits,
        },
        biomes: Strategy::Biomes {
            global_bits: f.biome_bits,
        },
    };
    let mut input: &[u8] = &p.chunk.sections;
    let mut sections = Vec::new();
    for _ in 0..f.dimension.sections() {
        take(&mut input, 4)?;
        let blocks = container(&mut input, formats.blocks)?;
        let biomes = container(&mut input, formats.biomes)?;
        sections.push(ChunkSection { blocks, biomes });
    }
    let mut heightmaps = Heightmaps::default();
    for h in p.chunk.heightmaps.iter() {
        let kind = HeightmapKind::ALL
            .into_iter()
            .find(|k| i32::from(*k as u8) == h.kind.0)
            .ok_or_else(|| bad("heightmap kind"))?;
        let words = h.data.iter().map(|w| w.cast_unsigned()).collect();
        heightmaps
            .unpack(kind, f.dimension.height, words)
            .map_err(|e| bad(&e.to_string()))?;
    }
    Ok(Chunk {
        // The protocol does not send scheduled ticks.
        ticks: orewyn_shared::world::ticks::ChunkTicks::default(),
        pos: ChunkPos { x: p.x, z: p.z },
        dimension: f.dimension,
        status: Status::Full,
        light: light(&p.light, sections.len(), f.dimension.sky_light).into(),
        sections,
        heightmaps,
        block_entities: block_entities::decode(p).into(),
        falling: None,
        minecarts: None,
        boats: None,
        placed: None,
        entities: None,
        claims: std::collections::BTreeMap::new(),
        data: Shared::default(),
        opaque: Shared::default(),
        formats,
    })
}

/// Takes the light sections that an update holds.
pub(super) fn merge(old: &mut [SectionLight], new: Vec<SectionLight>) {
    for (old, new) in old.iter_mut().zip(new) {
        if new != SectionLight::Unlit {
            *old = new;
        }
    }
}
