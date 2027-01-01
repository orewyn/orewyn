//! The parts of a chunk that are most of its size: the containers of its chunk sections, its
//! heightmaps and its light.

use super::light::{decode_light, encode_light};
use super::reader::{Reader, put_count};
use crate::world::chunk::{Chunk, Formats};
use crate::world::error::WorldError;
use crate::world::heightmap::{HeightmapKind, Heightmaps};
use crate::world::palette::{PalettedContainer, Strategy, WireView, direct_from_words, from_wire};
use crate::world::prelude::*;
use crate::world::section::ChunkSection;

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
    put_count(out, words.len());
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
    let (words, _) = r.take(n * 8)?.as_chunks::<8>();
    Ok(words.iter().map(|b| u64::from_le_bytes(*b)).collect())
}

pub(super) fn put_sections(out: &mut Vec<u8>, c: &Chunk) {
    for s in &c.sections {
        put_container(out, &s.blocks);
        put_container(out, &s.biomes);
    }
}

pub(super) fn put_heightmaps(out: &mut Vec<u8>, c: &Chunk) {
    let present: Vec<HeightmapKind> = HeightmapKind::ALL
        .into_iter()
        .filter(|k| c.heightmaps.get(*k, 0, 0).is_some())
        .collect();
    out.push(present.iter().fold(0u8, |m, k| m | (1 << *k as u8)));
    for k in present {
        for v in c.heightmaps.map(k).into_iter().flatten() {
            out.extend(v.to_le_bytes());
        }
    }
}

pub(super) fn get_sections(
    r: &mut Reader<'_>,
    count: usize,
    formats: Formats,
) -> Result<Vec<ChunkSection>, WorldError> {
    let mut sections = Vec::new();
    for _ in 0..count {
        sections.push(ChunkSection {
            blocks: get_container(r, formats.blocks)?,
            biomes: get_container(r, formats.biomes)?,
        });
    }
    Ok(sections)
}

pub(super) fn get_heightmaps(r: &mut Reader<'_>) -> Result<Heightmaps, WorldError> {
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
    Ok(heightmaps)
}

/// What a chunk that is held packed keeps as bytes: the containers of its chunk sections, its
/// heightmaps and its light. They have no version, as they never leave the process.
#[must_use]
pub fn encode_bulk(c: &Chunk) -> Vec<u8> {
    let mut out = Vec::new();
    put_sections(&mut out, c);
    put_heightmaps(&mut out, c);
    out.extend(encode_light(&c.light));
    out
}

/// Puts what [`encode_bulk`] wrote back into `c`, which says how many sections it has and how
/// they are stored.
///
/// # Errors
///
/// As [`decode_chunk`].
pub fn decode_bulk(bytes: &[u8], c: &mut Chunk) -> Result<(), WorldError> {
    let mut r = Reader::new(bytes);
    let sections = get_sections(&mut r, c.dimension.sections(), c.formats)?;
    let heightmaps = get_heightmaps(&mut r)?;
    let light = decode_light(r.rest())?;
    light.check(sections.len())?;
    (c.sections, c.heightmaps, c.light) = (sections, heightmaps, light.into());
    Ok(())
}
