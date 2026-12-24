//! Chunks that an upgrade leaves to be finished.

use crate::protocol::{Nbt, NbtCompound};
use orewyn_shared::world::Status;

use super::{chunk, codec};

#[test]
fn a_chunk_upgraded_to_noise_biomes_gets_a_biome_for_each_block() {
    let codec = codec();
    let mut nbt = codec.encode(&chunk(&codec)).unwrap();
    let text = |s: &str| Nbt::String(s.to_owned());
    let list = |items| Nbt::List(crate::protocol::NbtList::new(items).unwrap());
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
