//! Section light. Polar holds the sections of the build height; the chunk model also has one
//! section below and one above.

use crate::protocol::take;
use orewyn_shared::world::{ChunkLight, Dimension, LIGHT_BYTES, SectionLight};

/// The content byte: no light, all 0, all 15, or 2048 bytes that follow.
const MISSING: u8 = 0;
const EMPTY: u8 = 1;
const FULL: u8 = 2;
const PRESENT: u8 = 3;

fn array(input: &mut &[u8]) -> Result<SectionLight, String> {
    let bytes = take(input, LIGHT_BYTES).map_err(|e| e.to_string())?;
    let first = bytes.first().copied().unwrap_or(0);
    // One level everywhere is the uniform form, as the Anvil reader makes it.
    if first & 15 == first >> 4 && bytes.iter().all(|b| *b == first) {
        return Ok(SectionLight::Uniform(first & 15));
    }
    let data: [u8; LIGHT_BYTES] = bytes.try_into().map_err(|_| "a short light array")?;
    Ok(SectionLight::Data(Box::new(data)))
}

fn byte(input: &mut &[u8]) -> Result<u8, String> {
    Ok(take(input, 1).map_err(|e| e.to_string())?[0])
}

fn one(input: &mut &[u8], version: i16) -> Result<SectionLight, String> {
    let content = if version >= 7 {
        byte(input)?
    } else if byte(input)? != 0 {
        PRESENT
    } else {
        MISSING
    };
    match content {
        MISSING => Ok(SectionLight::Unlit),
        EMPTY => Ok(SectionLight::Uniform(0)),
        FULL => Ok(SectionLight::Uniform(15)),
        PRESENT => array(input),
        other => Err(format!("light content {other}")),
    }
}

/// The block and sky light of one section.
pub fn read(input: &mut &[u8], version: i16) -> Result<(SectionLight, SectionLight), String> {
    if version > 1 {
        return Ok((one(input, version)?, one(input, version)?));
    }
    if byte(input)? == 0 {
        return Ok((SectionLight::Unlit, SectionLight::Unlit));
    }
    Ok((array(input)?, array(input)?))
}

pub fn write(out: &mut Vec<u8>, light: Option<&SectionLight>) {
    match light {
        None | Some(SectionLight::Unlit) => out.push(MISSING),
        Some(SectionLight::Uniform(0)) => out.push(EMPTY),
        Some(SectionLight::Uniform(15)) => out.push(FULL),
        Some(SectionLight::Uniform(level)) => {
            out.push(PRESENT);
            out.extend_from_slice(&[(level & 15) * 0x11; LIGHT_BYTES]);
        }
        Some(SectionLight::Data(data)) => {
            out.push(PRESENT);
            out.extend_from_slice(&data[..]);
        }
    }
}

/// Gives the sections below and above a lit chunk the light of open sky and solid ground, so
/// that the chunk counts as lit. A layer with an unlit section inside stays as it is.
pub fn finish(light: &mut ChunkLight, dimension: Dimension) {
    let n = dimension.sections();
    let lit = |layer: &[SectionLight]| {
        layer
            .get(1..=n)
            .is_some_and(|l| l.iter().all(|s| *s != SectionLight::Unlit))
    };
    if !lit(&light.block) {
        return;
    }
    if !dimension.sky_light {
        for s in &mut light.sky {
            if *s == SectionLight::Unlit {
                *s = SectionLight::Uniform(0);
            }
        }
    }
    let sky = lit(&light.sky);
    if let (true, [first, .., last]) = (sky, &mut *light.sky) {
        *first = SectionLight::Uniform(0);
        *last = SectionLight::Uniform(if dimension.sky_light { 15 } else { 0 });
    }
    if let [first, .., last] = &mut *light.block {
        *first = SectionLight::Uniform(0);
        *last = SectionLight::Uniform(0);
    }
}

/// Whether the sections below and above the build height hold light that [`finish`] would not
/// give back.
pub fn lost(light: &ChunkLight) -> bool {
    let dark = |s: Option<&SectionLight>| {
        matches!(
            s,
            None | Some(SectionLight::Unlit | SectionLight::Uniform(0))
        )
    };
    !dark(light.block.first())
        || !dark(light.block.last())
        || !dark(light.sky.first())
        || matches!(light.sky.last(), Some(SectionLight::Data(_)))
}
