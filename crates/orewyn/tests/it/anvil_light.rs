//! `vanilla:anvil`: the light of a chunk that vanilla saved reaches the client.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use crate::anvil_world::start;
use crate::common::building::joined;
use orewyn::storage::anvil::{Compression, WorldFolder};
use orewyn::tools::testclient::protocol::{Nbt, NbtCompound, NbtList};

/// The chunk as vanilla stores open sky: no light arrays in the chunk sections above Y 0.
fn without_high_light(chunk: &NbtCompound) -> NbtCompound {
    chunk.iter().fold(NbtCompound::new(), |out, (key, value)| {
        let (Nbt::List(list), "sections") = (value, key) else {
            return out.with(key, value.clone());
        };
        let sections = list.items().iter().map(|item| {
            let section = item.as_compound().expect("a chunk section");
            let high = matches!(section.get("Y"), Some(Nbt::Byte(y)) if *y > 0);
            let kept = section
                .iter()
                .filter(|(k, _)| !(high && (*k == "SkyLight" || *k == "BlockLight")));
            Nbt::Compound(kept.fold(NbtCompound::new(), |c, (k, v)| c.with(k, v.clone())))
        });
        let sections = NbtList::new(sections.collect()).expect("one tag type");
        out.with(key, Nbt::List(sections))
    })
}

#[tokio::test]
async fn open_sky_that_a_save_leaves_out_reaches_the_client_as_full_sky_light() {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let instance = start(&world, Some(common::flat::flat())).await;
    drop(joined(&instance, "Steve").await);
    instance.shutdown().await;

    let mut regions = WorldFolder::new(&world)
        .dimension("minecraft:overworld", false)
        .unwrap();
    for (x, z) in regions.chunks().unwrap() {
        let chunk = regions.read_nbt(x, z).unwrap().expect("a stored chunk");
        let mut bytes = Vec::new();
        without_high_light(&chunk).encode_named("", &mut bytes);
        regions
            .write_chunk(x, z, &bytes, Compression::Zlib, 0)
            .unwrap();
    }
    drop(regions);

    let instance = start(&world, Some(common::flat::flat())).await;
    let client = joined(&instance, "Steve").await;
    assert_eq!(client.light_at(true, 5, 200, 5), Some(15));
    assert_eq!(client.light_at(false, 5, 200, 5), Some(0));
    instance.shutdown().await;
}
