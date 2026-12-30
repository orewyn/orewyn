//! Sky light of the chunk sections that a vanilla save leaves out.

use crate::wire::Nbt;
use orewyn_shared::world::{Chunk, ChunkPos, Dimension, SectionLight, Status};

use super::tests::codec;

/// Removes the `SkyLight` of the chunk sections `ys`, as vanilla leaves them out.
fn without_sky(nbt: &mut crate::wire::NbtCompound, ys: &[i8]) {
    let Some(Nbt::List(list)) = nbt.get("sections").cloned() else {
        panic!("no sections");
    };
    let items = list
        .items()
        .iter()
        .map(|item| {
            let section = item.as_compound().unwrap();
            let left_out = matches!(section.get("Y"), Some(Nbt::Byte(y)) if ys.contains(y));
            let mut kept = crate::wire::NbtCompound::new();
            for (key, value) in section.iter() {
                if !(left_out && key == "SkyLight") {
                    kept.insert(key, value.clone());
                }
            }
            Nbt::Compound(kept)
        })
        .collect();
    nbt.insert(
        "sections",
        Nbt::List(crate::wire::NbtList::new(items).unwrap()),
    );
}

/// The End is mostly void: vanilla saves no sky light for the empty sections under an island,
/// and reads each of them as the bottom layer of the section above it.
#[test]
fn a_missing_sky_layer_of_an_empty_section_repeats_the_layer_above() {
    let mut codec = codec();
    codec.dimension = Dimension::END;
    let formats = codec.registries.formats();
    let mut c = Chunk::empty(ChunkPos { x: 0, z: 0 }, codec.dimension, formats, 0, 0);
    c.status = Status::Full;
    // Stone in the chunk section at Y=2, with the void below it.
    c.set_block(0, 32, 0, 1);
    let count = c.sections.len() + 2;
    c.light.make_mut().block = vec![SectionLight::Uniform(0); count];
    c.light.make_mut().sky = vec![SectionLight::Uniform(15); count];
    let mut above = SectionLight::Uniform(15);
    above.set(3, 0, 5, 7);
    above.set(3, 1, 5, 2);
    // Slot 2 is the chunk section at Y=1.
    c.light.make_mut().sky[2] = above;
    let mut nbt = codec.encode(&c).unwrap();
    without_sky(&mut nbt, &[-1, 0]);

    let sky = codec.decode(&nbt).unwrap().light.into_inner().sky;
    for slot in [0, 1] {
        assert_eq!(sky[slot].get(0, 0, 0), Some(15), "slot {slot}");
        for y in [0, 8, 15] {
            assert_eq!(sky[slot].get(3, y, 5), Some(7), "slot {slot} at y {y}");
        }
    }

    // A section with blocks and no saved layer is dark.
    without_sky(&mut nbt, &[2]);
    let sky = codec.decode(&nbt).unwrap().light.into_inner().sky;
    assert_eq!(sky[3], SectionLight::Uniform(0));
}
