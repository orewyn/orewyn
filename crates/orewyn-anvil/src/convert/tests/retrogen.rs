//! Chunks that an upgrade leaves to be finished.

use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::{HeightmapKind, Status};

use super::{ChunkCodec, chunk, codec};

#[test]
fn a_chunk_upgraded_to_noise_biomes_gets_a_biome_for_each_block() {
    let codec = codec();
    let mut nbt = codec.encode(&chunk(&codec)).unwrap();
    let text = |s: &str| Nbt::String(s.to_owned());
    let list = |items| Nbt::List(crate::wire::NbtList::new(items).unwrap());
    let retrogen = NbtCompound::new()
        .with("target_status", text("minecraft:full"))
        .with("statuses_to_rerun", list(vec![text("minecraft:biomes")]));
    nbt.insert("status", text("minecraft:noise_biomes"));
    nbt.insert("retrogen", Nbt::Compound(retrogen));
    let Some(Nbt::List(sections)) = nbt.get("sections") else {
        panic!("no sections");
    };
    let mut sections = sections.items().to_vec();
    for item in &mut sections {
        let Nbt::Compound(s) = item else { continue };
        if s.remove("biomes").is_some() {
            // The cell at x 4..8 is desert, the others plains.
            let mut words = vec![0i64; 1];
            words[0] = 2;
            let noise = NbtCompound::new()
                .with(
                    "palette",
                    list(vec![text("minecraft:plains"), text("minecraft:desert")]),
                )
                .with("data", Nbt::LongArray(words));
            s.insert("noise_biomes", Nbt::Compound(noise));
        }
    }
    nbt.insert("sections", list(sections));
    let read = codec.decode(&nbt).unwrap();
    assert_eq!(read.status, Status::Full);
    let section = &read.sections[0];
    assert_eq!(section.biomes.get((3 << 8) | (3 << 4) | 4), 1);
    assert_eq!(section.biomes.get(4 << 8 | 4), 0);
    assert!(codec.encode(&read).unwrap().get("retrogen").is_none());
}

/// A chunk from before 1.18 as vanilla's `--forceUpgrade` leaves it, and as vanilla leaves
/// one that it loaded only as a neighbour: a low status, and the real one in `retrogen`.
fn half_upgraded(codec: &ChunkCodec, status: &str, y_pos: bool) -> NbtCompound {
    let mut nbt = codec.encode(&chunk(codec)).unwrap();
    let retrogen = NbtCompound::new()
        .with("has_below_zero_retrogen", Nbt::Byte(1))
        .with("target_status", Nbt::String("minecraft:spawn".to_owned()));
    nbt.insert("status", Nbt::String(status.to_owned()));
    nbt.insert("retrogen", Nbt::Compound(retrogen));
    if !y_pos {
        nbt.remove("yPos");
    }
    // `--forceUpgrade` writes the `Y` of some chunk sections as an Int.
    let Some(Nbt::List(sections)) = nbt.get("sections") else {
        panic!("no sections");
    };
    let mut sections = sections.items().to_vec();
    for item in &mut sections {
        let Nbt::Compound(s) = item else { continue };
        if let Some(&Nbt::Byte(y)) = s.get("Y") {
            s.insert("Y", Nbt::Int(y.into()));
        }
    }
    let sections = crate::wire::NbtList::new(sections).unwrap();
    nbt.insert("sections", Nbt::List(sections));
    nbt
}

#[test]
fn a_chunk_half_upgraded_from_before_1_18_has_its_target_status() {
    let codec = codec();
    let kept = codec
        .decode(&codec.encode(&chunk(&codec)).unwrap())
        .unwrap();
    for (status, y_pos) in [
        ("minecraft:empty", false),
        ("minecraft:structure_starts", true),
    ] {
        let read = codec.decode(&half_upgraded(&codec, status, y_pos)).unwrap();
        assert_eq!(read.status, Status::Light, "{status}");
        assert_eq!(read.sections, kept.sections, "{status}");
        // The stored ones count from y 0, and the light is of the old height.
        assert_eq!(read.heightmaps.map(HeightmapKind::WorldSurface), None);
        assert!(!read.light.is_lit());
        assert!(codec.encode(&read).unwrap().get("retrogen").is_none());
    }
}

#[test]
fn only_a_chunk_from_the_old_bottom_may_lack_its_y_pos() {
    let codec = codec();
    let mut nbt = codec.encode(&chunk(&codec)).unwrap();
    nbt.remove("yPos");
    assert!(codec.decode(&nbt).is_err());
}
