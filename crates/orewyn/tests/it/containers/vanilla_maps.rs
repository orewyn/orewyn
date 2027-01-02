//! A map that vanilla saved names its dimension as vanilla does, and works in Orewyn.

use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::tools::testclient::MapPicture;

use super::maps::{marked, take_map, until, write_map};
use crate::common;
use common::building::{joined, registry_id, start, world};

#[tokio::test]
async fn a_map_of_a_vanilla_world_marks_the_player_who_carries_it() {
    let dir = tempfile::tempdir().unwrap();
    let data = NbtCompound::new()
        .with("dimension", Nbt::String("minecraft:overworld".into()))
        .with("xCenter", Nbt::Int(0))
        .with("zCenter", Nbt::Int(0))
        .with("colors", Nbt::ByteArray(vec![4; 16_384]));
    write_map(dir.path(), 0, data);
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;

    take_map(&mut ann, 0).await;
    let player = registry_id("map_decoration_type", "player");
    let mut picture = MapPicture::default();
    until(&mut ann, &mut picture, |p| marked(p) == [player]).await;
    instance.shutdown().await;
}
