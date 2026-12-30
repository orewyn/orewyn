//! The light of a chunk as bytes.

use super::reader::Reader;
use crate::world::error::WorldError;
use crate::world::light::{ChunkLight, LIGHT_BYTES, SectionLight};
use crate::world::prelude::*;
use alloc::sync::Arc;

/// The light of a chunk as bytes. Each layer (sky, block) is a count, then entries.
/// Each entry is a tag (0 unlit, 1 uniform with a level byte, 2 data with 2048 bytes).
#[must_use]
pub fn encode_light(l: &ChunkLight) -> Vec<u8> {
    let mut out = Vec::new();
    for layer in [&l.sky, &l.block] {
        out.extend(u16::try_from(layer.len()).unwrap_or(u16::MAX).to_le_bytes());
        for s in layer {
            match s {
                SectionLight::Unlit => out.push(0),
                SectionLight::Uniform(v) => out.extend([1, *v]),
                SectionLight::Data(d) => {
                    out.push(2);
                    out.extend_from_slice(&d[..]);
                }
            }
        }
    }
    out
}

/// Reads light from [`encode_light`] bytes.
///
/// # Errors
///
/// Fails on bytes that end early, a wrong tag or a level above 15.
pub fn decode_light(bytes: &[u8]) -> Result<ChunkLight, WorldError> {
    let mut r = Reader::new(bytes);
    let mut layers = Vec::new();
    for _ in 0..2 {
        let n = usize::from(r.u16()?);
        let mut layer = Vec::new();
        for _ in 0..n {
            layer.push(match r.u8()? {
                0 => SectionLight::Unlit,
                1 => match r.u8()? {
                    v @ 0..=15 => SectionLight::Uniform(v),
                    _ => return Err(WorldError::Invalid("a light level above 15".to_owned())),
                },
                2 => {
                    let mut d = [0u8; LIGHT_BYTES];
                    d.copy_from_slice(r.take(LIGHT_BYTES)?);
                    SectionLight::Data(Arc::new(d))
                }
                _ => return Err(WorldError::Malformed("unknown light tag")),
            });
        }
        layers.push(layer);
    }
    r.finish()?;
    let block = layers.pop().unwrap_or_default();
    let sky = layers.pop().unwrap_or_default();
    Ok(ChunkLight { sky, block })
}
