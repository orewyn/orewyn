//! The world that a generator is asked about, and the chunks around a structure that it places,
//! as `orewyn:world-gen` carries them.

use super::reader::{Reader, put_blob};
use super::{decode_chunk, encode_chunk};
use crate::world::chunk::Chunk;
use crate::world::error::WorldError;
use crate::world::pos::ChunkPos;
use crate::world::prelude::*;
use crate::world::preset::{Flat, FlatLayer, Preset};
use crate::world::provider::WorldCtx;

fn put_str(out: &mut Vec<u8>, s: &str) {
    put_blob(out, s.as_bytes());
}

fn text(r: &mut Reader<'_>) -> Result<String, WorldError> {
    core::str::from_utf8(r.blob()?)
        .map(Into::into)
        .map_err(|_| WorldError::Malformed("a name is not UTF-8"))
}

fn flag(r: &mut Reader<'_>) -> Result<bool, WorldError> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(WorldError::Malformed("a flag is neither 0 nor 1")),
    }
}

/// What a generator knows of a world, as bytes.
#[must_use]
pub fn encode_world(world: &WorldCtx) -> Vec<u8> {
    let mut out = Vec::new();
    put_str(&mut out, &world.world);
    out.extend(world.seed.to_le_bytes());
    out.push(u8::from(world.structures));
    put_str(&mut out, &world.dimension);
    put_preset(&mut out, &world.preset);
    out
}

/// Reads [`encode_world`] bytes.
///
/// # Errors
///
/// Fails on bytes that end early, run on or hold a preset that does not exist.
pub fn decode_world(bytes: &[u8]) -> Result<WorldCtx, WorldError> {
    let mut r = Reader::new(bytes);
    let world = text(&mut r)?;
    let low = u64::from(r.u32()?);
    let seed = (low | (u64::from(r.u32()?) << 32)).cast_signed();
    let structures = flag(&mut r)?;
    let dimension = text(&mut r)?;
    let preset = preset(&mut r)?;
    r.finish()?;
    Ok(WorldCtx {
        world,
        seed,
        structures,
        dimension,
        preset,
    })
}

fn put_preset(out: &mut Vec<u8>, preset: &Preset) {
    match preset {
        Preset::Normal => out.push(0),
        Preset::LargeBiomes => out.push(1),
        Preset::Amplified => out.push(2),
        Preset::SingleBiome(biome) => {
            out.push(3);
            put_str(out, biome);
        }
        Preset::Flat(flat) => {
            out.push(4);
            put_flat(out, flat);
        }
    }
}

fn put_count(out: &mut Vec<u8>, n: usize) {
    out.extend(u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes());
}

fn put_flat(out: &mut Vec<u8>, flat: &Flat) {
    put_count(out, flat.layers.len());
    for layer in &flat.layers {
        put_str(out, &layer.block);
        out.extend(layer.height.to_le_bytes());
    }
    put_str(out, &flat.biome);
    out.push(u8::from(flat.features));
    out.push(u8::from(flat.lakes));
    out.push(u8::from(flat.structure_sets.is_some()));
    let sets = flat.structure_sets.as_deref().unwrap_or_default();
    put_count(out, sets.len());
    for set in sets {
        put_str(out, set);
    }
}

fn preset(r: &mut Reader<'_>) -> Result<Preset, WorldError> {
    Ok(match r.u8()? {
        0 => Preset::Normal,
        1 => Preset::LargeBiomes,
        2 => Preset::Amplified,
        3 => Preset::SingleBiome(text(r)?),
        4 => Preset::Flat(Box::new(flat(r)?)),
        _ => return Err(WorldError::Malformed("no such preset")),
    })
}

fn flat(r: &mut Reader<'_>) -> Result<Flat, WorldError> {
    let mut layers = Vec::new();
    for _ in 0..r.count(8)? {
        layers.push(FlatLayer {
            block: text(r)?,
            height: r.u32()?,
        });
    }
    let biome = text(r)?;
    let (features, lakes, limited) = (flag(r)?, flag(r)?, flag(r)?);
    let mut sets = Vec::new();
    for _ in 0..r.count(4)? {
        sets.push(text(r)?);
    }
    Ok(Flat {
        layers,
        biome,
        features,
        lakes,
        structure_sets: limited.then_some(sets),
    })
}

/// The corners, lowest and highest, of the chunks that a placed structure covers, as bytes. There
/// are no bytes when no structure starts.
#[must_use]
pub fn encode_area(area: Option<(ChunkPos, ChunkPos)>) -> Vec<u8> {
    area.map_or_else(Vec::new, |(low, high)| {
        [low.x, low.z, high.x, high.z]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    })
}

/// Reads [`encode_area`] bytes.
///
/// # Errors
///
/// Fails if the length is neither 0 nor 16.
pub fn decode_area(bytes: &[u8]) -> Result<Option<(ChunkPos, ChunkPos)>, WorldError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let mut r = Reader::new(bytes);
    let low = ChunkPos {
        x: r.i32()?,
        z: r.i32()?,
    };
    let high = ChunkPos {
        x: r.i32()?,
        z: r.i32()?,
    };
    r.finish()?;
    Ok(Some((low, high)))
}

/// Chunks as bytes: a count, then the bytes of each.
#[must_use]
pub fn encode_chunks<'a>(chunks: impl ExactSizeIterator<Item = &'a Chunk>) -> Vec<u8> {
    let mut out = Vec::new();
    put_count(&mut out, chunks.len());
    for chunk in chunks {
        put_blob(&mut out, &encode_chunk(chunk));
    }
    out
}

/// Reads [`encode_chunks`] bytes.
///
/// # Errors
///
/// As [`decode_chunk`].
pub fn decode_chunks(bytes: &[u8]) -> Result<Vec<Chunk>, WorldError> {
    let mut r = Reader::new(bytes);
    let mut out = Vec::new();
    for _ in 0..r.count(4)? {
        out.push(decode_chunk(r.blob()?)?);
    }
    r.finish()?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_comes_back_from_its_bytes() {
        let flat = Flat {
            structure_sets: None,
            ..Flat::default()
        };
        for preset in [
            Preset::Normal,
            Preset::SingleBiome("minecraft:desert".into()),
            Preset::Flat(Box::default()),
            Preset::Flat(Box::new(flat)),
        ] {
            let world = WorldCtx {
                world: "test:a".into(),
                seed: -5,
                structures: false,
                dimension: "minecraft:the_end".into(),
                preset,
            };
            assert_eq!(decode_world(&encode_world(&world)), Ok(world));
        }
        assert!(decode_world(&[1, 0, 0]).is_err());
    }

    #[test]
    fn an_area_comes_back_from_its_bytes() {
        let area = Some((ChunkPos { x: -1, z: 2 }, ChunkPos { x: 3, z: 4 }));
        assert_eq!(decode_area(&encode_area(area)), Ok(area));
        assert_eq!(decode_area(&encode_area(None)), Ok(None));
    }
}
