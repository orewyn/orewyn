//! Section light as chunk NBT stores it: two 2048 byte arrays.

use loam_protocol::Nbt;
use loam_world::{LIGHT_BYTES, SectionLight};

/// Bytes of one horizontal layer of a section: 256 nibbles.
const LAYER_BYTES: usize = 128;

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

/// One level everywhere is the uniform form, so a round trip is exact.
fn compact(data: Box<[u8; LIGHT_BYTES]>) -> SectionLight {
    let first = data[0];
    if first & 15 == first >> 4 && data.iter().all(|b| *b == first) {
        return SectionLight::Uniform(first & 15);
    }
    SectionLight::Data(data)
}

/// The sky light that vanilla gives a section whose array is left out: the lowest layer of
/// the next section above that has one, repeated upwards.
pub fn below(above: &SectionLight) -> SectionLight {
    match above {
        SectionLight::Data(data) => {
            let mut out = Box::new([0u8; LIGHT_BYTES]);
            for layer in out.chunks_mut(LAYER_BYTES) {
                layer.copy_from_slice(&data[..LAYER_BYTES]);
            }
            compact(out)
        }
        other => other.clone(),
    }
}

/// Reads the sky layers, top down, as vanilla reads a chunk with its light on.
pub fn fill_sky(stored: &[Option<SectionLight>]) -> Vec<SectionLight> {
    let mut above = SectionLight::Uniform(15);
    let mut out: Vec<SectionLight> = stored
        .iter()
        .rev()
        .map(|s| {
            let light = s.clone().unwrap_or_else(|| below(&above));
            if s.is_some() {
                above = light.clone();
            }
            light
        })
        .collect();
    out.reverse();
    out
}

/// The sky arrays to write: an all dark layer is written when leaving it out would not
/// read as dark.
pub fn write_sky(layers: &[SectionLight]) -> Vec<Option<Nbt>> {
    let mut derived = SectionLight::Uniform(15);
    let mut out: Vec<Option<Nbt>> = layers
        .iter()
        .rev()
        .map(|light| {
            let array = write(light).or_else(|| {
                let dark_needed = *light == SectionLight::Uniform(0)
                    && below(&derived) != SectionLight::Uniform(0);
                dark_needed.then(|| Nbt::ByteArray(vec![0; LIGHT_BYTES]))
            });
            if array.is_some() {
                derived = light.clone();
            }
            array
        })
        .collect();
    out.reverse();
    out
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
