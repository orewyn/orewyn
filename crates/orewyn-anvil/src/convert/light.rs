//! Section light as chunk NBT stores it: two 2048 byte arrays.

use crate::wire::Nbt;
use orewyn_shared::world::{LIGHT_BYTES, SectionLight};
use std::sync::Arc;

/// Reads a light array. `lit` says whether the chunk's light is on: a missing array of a lit
/// chunk is all zero (vanilla leaves out empty layers), and an unlit chunk has no light at all.
pub fn read(array: Option<&Nbt>, lit: bool) -> SectionLight {
    if !lit {
        return SectionLight::Unlit;
    }
    match array {
        Some(Nbt::ByteArray(bytes)) if bytes.len() == LIGHT_BYTES => {
            let mut data = [0u8; LIGHT_BYTES];
            for (slot, b) in data.iter_mut().zip(bytes) {
                *slot = b.cast_unsigned();
            }
            compact(&data)
        }
        _ => SectionLight::Uniform(0),
    }
}

/// The light of a section whose every layer is the bottom layer of `above`.
pub fn repeat_bottom(above: &SectionLight) -> SectionLight {
    match above {
        SectionLight::Data(data) => {
            let mut out = [0u8; LIGHT_BYTES];
            // 16 layers of 256 nibbles, the lowest first.
            for layer in out.as_chunks_mut::<{ LIGHT_BYTES / 16 }>().0 {
                layer.copy_from_slice(&data[..LIGHT_BYTES / 16]);
            }
            compact(&out)
        }
        other => other.clone(),
    }
}

/// One level everywhere is the uniform form, so a round trip is exact.
fn compact(data: &[u8; LIGHT_BYTES]) -> SectionLight {
    let first = data[0];
    if first & 15 == first >> 4 && data.iter().all(|b| *b == first) {
        return SectionLight::Uniform(first & 15);
    }
    SectionLight::Data(Arc::new(*data))
}

/// Whether vanilla stores an array for the light of a section: it leaves out darkness.
pub fn is_stored(light: &SectionLight) -> bool {
    match light {
        SectionLight::Unlit | SectionLight::Uniform(0) => false,
        SectionLight::Uniform(_) => true,
        SectionLight::Data(data) => data.iter().any(|b| *b != 0),
    }
}

/// Appends the 2048 bytes of the array of a stored light.
pub fn write_bytes(light: &SectionLight, out: &mut Vec<u8>) {
    match light {
        SectionLight::Unlit => {}
        SectionLight::Uniform(level) => {
            let b = (level & 15) | ((level & 15) << 4);
            out.resize(out.len() + LIGHT_BYTES, b);
        }
        SectionLight::Data(data) => out.extend_from_slice(&data[..]),
    }
}
