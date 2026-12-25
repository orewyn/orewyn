//! A chunk as bytes.

use crate::world::prelude::*;
use alloc::collections::BTreeMap;

use super::CHUNK_FORMAT;
use super::light::{decode_light, encode_light};
use super::reader::{Reader, put_blob};
use super::ticks::{get_ticks, put_ticks};
use crate::world::chunk::{BlockEntity, Chunk, Formats};
use crate::world::dimension::Dimension;
use crate::world::error::WorldError;
use crate::world::heightmap::{HeightmapKind, Heightmaps};
use crate::world::palette::{PalettedContainer, Strategy, WireView, direct_from_words, from_wire};
use crate::world::pos::{BlockPos, ChunkPos};
use crate::world::section::ChunkSection;
use crate::world::status::Status;

fn put_container(out: &mut Vec<u8>, c: &PalettedContainer) {
    match c.wire() {
        WireView::Single(v) => {
            out.extend([0, 0]);
            out.extend(v.to_le_bytes());
        }
        WireView::Indirect {
            bits,
            palette,
            words,
        } => {
            out.extend([1, bits]);
            out.extend(
                u16::try_from(palette.len())
                    .unwrap_or(u16::MAX)
                    .to_le_bytes(),
            );
            for v in palette {
                out.extend(v.to_le_bytes());
            }
            put_words(out, words);
        }
        WireView::Direct { bits, words } => {
            out.extend([2, bits]);
            put_words(out, words);
        }
    }
}

fn put_words(out: &mut Vec<u8>, words: &[u64]) {
    out.extend(u32::try_from(words.len()).unwrap_or(u32::MAX).to_le_bytes());
    for w in words {
        out.extend(w.to_le_bytes());
    }
}

fn get_container(r: &mut Reader, strategy: Strategy) -> Result<PalettedContainer, WorldError> {
    let (tag, bits) = (r.u8()?, r.u8()?);
    let (palette, words) = match tag {
        0 => (vec![r.u32()?], Vec::new()),
        1 => {
            let n = usize::from(r.u16()?);
            let palette = (0..n).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
            (palette, get_words(r)?)
        }
        2 => (Vec::new(), get_words(r)?),
        _ => return Err(WorldError::Malformed("unknown container tag")),
    };
    if tag == 2 {
        return direct_from_words(strategy, words);
    }
    from_wire(strategy, bits, palette, words)
}

fn get_words(r: &mut Reader) -> Result<Vec<u64>, WorldError> {
    let n = r.count(8)?;
    (0..n)
        .map(|_| {
            let b = r.take(8)?;
            let mut a = [0u8; 8];
            a.copy_from_slice(b);
            Ok(u64::from_le_bytes(a))
        })
        .collect()
}

/// A chunk as bytes. A chunk never fails to encode.
#[must_use]
pub fn encode_chunk(c: &Chunk) -> Vec<u8> {
    let mut out = vec![CHUNK_FORMAT, c.status as u8];
    for v in [c.pos.x, c.pos.z, c.dimension.min_y, c.dimension.height] {
        out.extend(v.to_le_bytes());
    }
    out.push(u8::from(c.dimension.sky_light));
    for s in [c.formats.blocks, c.formats.biomes] {
        out.push(s.global_bits());
    }
    for s in &c.sections {
        put_container(&mut out, &s.blocks);
        put_container(&mut out, &s.biomes);
    }
    let present: Vec<HeightmapKind> = HeightmapKind::ALL
        .into_iter()
        .filter(|k| c.heightmaps.map(*k).is_some())
        .collect();
    out.push(present.iter().fold(0u8, |m, k| m | (1 << *k as u8)));
    for k in present {
        for v in c.heightmaps.map(k).into_iter().flatten() {
            out.extend(v.to_le_bytes());
        }
    }
    put_blob(&mut out, &encode_light(&c.light));
    out.extend(
        u32::try_from(c.block_entities.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    for e in c.block_entities.values() {
        for v in [e.pos.x, e.pos.y, e.pos.z] {
            out.extend(v.to_le_bytes());
        }
        put_blob(&mut out, &e.nbt);
    }
    put_ticks(&mut out, &c.ticks);
    put_blob(&mut out, &c.opaque);
    out
}

fn get_block_entities(r: &mut Reader<'_>) -> Result<BTreeMap<BlockPos, BlockEntity>, WorldError> {
    let mut out = BTreeMap::new();
    for _ in 0..r.count(16)? {
        let pos = BlockPos {
            x: r.i32()?,
            y: r.i32()?,
            z: r.i32()?,
        };
        let nbt = r.blob()?.to_vec();
        out.insert(pos, BlockEntity { pos, nbt });
    }
    Ok(out)
}

/// Reads a chunk from [`encode_chunk`] bytes.
///
/// # Errors
///
/// Fails on bytes that end early, a wrong tag or count, or data that breaks a rule of the model.
pub fn decode_chunk(bytes: &[u8]) -> Result<Chunk, WorldError> {
    let mut r = Reader::new(bytes);
    if r.u8()? != CHUNK_FORMAT {
        return Err(WorldError::Malformed("unknown chunk format"));
    }
    let status = Status::from_u8(r.u8()?).ok_or(WorldError::Malformed("unknown status"))?;
    let pos = ChunkPos {
        x: r.i32()?,
        z: r.i32()?,
    };
    let dimension = Dimension {
        min_y: r.i32()?,
        height: r.i32()?,
        sky_light: r.u8()? != 0,
    };
    if !dimension.is_valid() {
        return Err(WorldError::Invalid("the dimension height".to_owned()));
    }
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: r.u8()?,
        },
        biomes: Strategy::Biomes {
            global_bits: r.u8()?,
        },
    };
    let mut sections = Vec::new();
    for _ in 0..dimension.sections() {
        sections.push(ChunkSection {
            blocks: get_container(&mut r, formats.blocks)?,
            biomes: get_container(&mut r, formats.biomes)?,
        });
    }
    let mask = r.u8()?;
    let mut heightmaps = Heightmaps::default();
    for k in HeightmapKind::ALL
        .into_iter()
        .filter(|k| mask & (1 << *k as u8) != 0)
    {
        let mut v = [0u16; 256];
        for slot in &mut v {
            *slot = r.u16()?;
        }
        heightmaps.set_map(k, v);
    }
    let light = decode_light(r.blob()?)?;
    light.check(sections.len())?;
    let block_entities = get_block_entities(&mut r)?;
    let ticks = get_ticks(&mut r)?;
    let opaque = r.blob()?.to_vec();
    r.finish()?;
    Ok(Chunk {
        pos,
        dimension,
        status,
        sections,
        heightmaps,
        light,
        block_entities,
        ticks,
        // ponytail: the byte contract has no falling blocks, so a storage plugin loses those in
        // the air. Upgrade path: the entity contract of 0.3.0.
        falling: None,
        minecarts: None,
        boats: None,
        // ponytail: nor the placed entities, minecarts or boats. Upgrade path: the same contract.
        placed: None,
        entities: None,
        // ponytail: nor the claims of points of interest. Upgrade path: the POI contract for
        // plugins.
        claims: BTreeMap::new(),
        // ponytail: nor what plugins store on the chunk and its blocks, so a storage plugin
        // loses that. Upgrade path: a field of the next version of the chunk bytes.
        data: BTreeMap::new(),
        opaque,
        formats,
    })
}
