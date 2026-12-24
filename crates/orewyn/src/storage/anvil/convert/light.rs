//! Section light as chunk NBT stores it: two 2048 byte arrays.

use crate::protocol::Nbt;
use orewyn_shared::world::{LIGHT_BYTES, SectionLight};

/// Reads a light array. `lit` says whether the chunk's light is on: a missing array of a lit
/// chunk is all zero (vanilla leaves out empty layers), and an unlit chunk has no light at all.
pub fn read(array: Option<&Nbt>, lit: bool) -> SectionLight {
    if !lit {
        return SectionLight::Unlit;
    }
    match array {
        Some(Nbt::ByteArray(bytes)) if bytes.len() == LIGHT_BYTES => {
            let mut data = Box::new([0u8; LIGHT_BYTES]);
            for (slot, b) in data.iter_mut().zip(bytes) {
                *slot = b.cast_unsigned();
            }
            compact(data)
        }
        _ => SectionLight::Uniform(0),
    }
}

/// The light of a section whose every layer is the bottom layer of `above`.
pub fn repeat_bottom(above: &SectionLight) -> SectionLight {
    match above {
        SectionLight::Data(data) => {
            let mut out = Box::new([0u8; LIGHT_BYTES]);
            // 16 layers of 256 nibbles, the lowest first.
            for layer in out.as_chunks_mut::<{ LIGHT_BYTES / 16 }>().0 {
                layer.copy_from_slice(&data[..LIGHT_BYTES / 16]);
            }
            compact(out)
        }
        other => other.clone(),
    }
}

/// One level everywhere is the uniform form, so a round trip is exact.
fn compact(data: Box<[u8; LIGHT_BYTES]>) -> SectionLight {
    let first = data[0];
    if first & 15 == first >> 4 && data.iter().all(|b| *b == first) {
        return SectionLight::Uniform(first & 15);
    }
    SectionLight::Data(data)
}

/// The array of a section's light, or `None` when vanilla leaves it out.
pub fn write(light: &SectionLight) -> Option<Nbt> {
    let bytes: Vec<i8> = match light {
        SectionLight::Unlit | SectionLight::Uniform(0) => return None,
        SectionLight::Uniform(level) => {
            let b = ((level & 15) | ((level & 15) << 4)).cast_signed();
            vec![b; LIGHT_BYTES]
        }
        SectionLight::Data(data) => {
            if data.iter().all(|b| *b == 0) {
                return None;
            }
            data.iter().map(|b| b.cast_signed()).collect()
        }
    };
    Some(Nbt::ByteArray(bytes))
}
