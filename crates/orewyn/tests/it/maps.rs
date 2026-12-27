//! Filled maps: what a client sees of the map that it holds, against vanilla's recording of
//! the same blocks (`cargo xtask map-record`, ADR-0672).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::Nbt;
use orewyn::storage::anvil::read_gzip_nbt;
use orewyn::tools::testclient::protocol::VarInt;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, DataComponent, InteractionHand,
};
use orewyn::tools::testclient::{MapPicture, Seen, TestClient};
use serde_json::Value;

use crate::common;

use common::building::{item, joined, registry_id, start, world};
use common::worlds::entity_kind;

const CASES: &str = include_str!("../maps/cases.json");
const RECORDING: &str = include_str!("../maps/recording.json");

fn config(storage: Option<&Path>) -> String {
    // The map reaches 64 blocks from its middle, so six chunks of view hold all of it.
    world("survival", 0.5, storage).replace("view-distance = 2", "view-distance = 6")
}

/// Ann's picture of the maps that reach her in the next `ms` milliseconds.
async fn watch(client: &mut TestClient, picture: &mut MapPicture, ms: u64) {
    for seen in client.seen_for(Duration::from_millis(ms)).await.unwrap() {
        if let Seen::MapData(update) = seen {
            picture.apply(&update);
        }
    }
}

/// Gives Ann an empty map, which she uses.
async fn use_map(instance: &Instance, ann: &mut TestClient) {
    instance.command("give Ann map");
    watch(ann, &mut MapPicture::default(), 500).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
}

/// The pixels of the area that the cases build, which do not depend on the ground around it.
fn built(rows: &[String]) -> Vec<String> {
    let cases: Value = serde_json::from_str(CASES).unwrap();
    let edge = |i: usize| usize::try_from(cases["area"][i].as_i64().unwrap() + 64).unwrap();
    let rows = &rows[edge(1)..=edge(3)];
    rows.iter()
        .map(|r| r[2 * edge(0)..2 * edge(2) + 2].to_owned())
        .collect()
}

#[tokio::test]
async fn a_held_map_shows_the_land_in_vanilla_colours() {
    let cases: Value = serde_json::from_str(CASES).unwrap();
    let recording: Vec<String> = serde_json::from_str(RECORDING).unwrap();
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for line in cases["build"].as_array().unwrap() {
        instance.command(line.as_str().unwrap());
    }
    let [x, y, z] = [0, 1, 2].map(|i| cases["player"][i].clone());
    instance.command(&format!("tp Ann {x} {y} {z}"));
    let mut picture = MapPicture::default();
    watch(&mut ann, &mut picture, 2_000).await;
    use_map(&instance, &mut ann).await;
    let want = built(&recording);
    let rows = |p: &MapPicture| {
        let text = p.to_text();
        built(&text.lines().map(str::to_owned).collect::<Vec<_>>())
    };
    for _ in 0..100 {
        watch(&mut ann, &mut picture, 200).await;
        if rows(&picture) == want {
            break;
        }
    }
    assert_eq!(rows(&picture), want);
    // Ann is the one marker, in the middle.
    let player = registry_id("map_decoration_type", "player");
    let markers: Vec<_> = picture
        .markers
        .iter()
        .map(|m| (m.decoration_type.0, m.x, m.y))
        .collect();
    assert_eq!(markers, [(player, 1, 1)]);
    instance.shutdown().await;
}

/// Watches until `done` holds of the picture.
async fn until(
    client: &mut TestClient,
    picture: &mut MapPicture,
    done: impl Fn(&MapPicture) -> bool,
) {
    for _ in 0..150 {
        watch(client, picture, 200).await;
        if done(picture) {
            return;
        }
    }
    panic!("{:?} {:#?}", picture.markers, common::logs::lines());
}

/// The types of the markers, sorted.
fn marked(picture: &MapPicture) -> Vec<i32> {
    let mut kinds: Vec<i32> = picture.markers.iter().map(|m| m.decoration_type.0).collect();
    kinds.sort_unstable();
    kinds
}

fn drawn(picture: &MapPicture) -> bool {
    picture.colors.iter().filter(|c| **c != 0).count() > 4_000
}

/// The colours of `maps/0.dat` of the save.
fn saved_colors(save: &Path) -> Vec<u8> {
    let path = save.join("data/minecraft/maps/0.dat");
    let root = read_gzip_nbt(&path).unwrap();
    let data = root.get("data").and_then(Nbt::as_compound).unwrap();
    let Some(Nbt::ByteArray(colors)) = data.get("colors") else {
        panic!("no colours: {data:?}");
    };
    colors.iter().map(|c| c.cast_unsigned()).collect()
}

#[tokio::test]
async fn a_framed_map_marks_its_frame_for_everyone_and_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(dir.path()));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut held = MapPicture::default();
    use_map(&instance, &mut ann).await;
    until(&mut ann, &mut held, drawn).await;
    // Bob has no map and is told of none.
    let mut bob = joined(&instance, "Bob").await;
    let mut seen_by_bob = MapPicture::default();
    watch(&mut bob, &mut seen_by_bob, 1_000).await;
    assert_eq!(seen_by_bob.id, -1);
    // Ann hangs a frame on the floor and puts the map in it.
    instance.command("give Ann item_frame");
    watch(&mut ann, &mut held, 500).await;
    ann.select_slot(1).await.unwrap();
    ann.use_item_on([1, 62, 2], BlockFace::Up, 2).await.unwrap();
    watch(&mut ann, &mut held, 800).await;
    let frame = ann.entity_of_kind(entity_kind("item_frame")).unwrap();
    ann.select_slot(0).await.unwrap();
    ann.use_entity(frame, InteractionHand::MainHand).await.unwrap();
    let kind = registry_id("map_decoration_type", "frame");
    until(&mut bob, &mut seen_by_bob, |p| marked(p) == [kind]).await;
    assert_eq!(seen_by_bob.id, 0);
    assert!(drawn(&seen_by_bob));
    drop((ann, bob));
    instance.shutdown().await;
    assert_eq!(saved_colors(dir.path()), seen_by_bob.colors);

    // After a restart, the frame shows the map as the save has it.
    let instance = start(&config, "stone").await;
    let mut cy = joined(&instance, "Cy").await;
    let mut after = MapPicture::default();
    until(&mut cy, &mut after, |p| marked(p) == [kind] && drawn(p)).await;
    assert_eq!(after.colors, seen_by_bob.colors);
    instance.shutdown().await;
}

#[tokio::test]
async fn holders_of_one_map_see_each_other() {
    let config = config(None).replace("survival", "creative");
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let mut by_ann = MapPicture::default();
    let mut by_bob = MapPicture::default();
    use_map(&instance, &mut ann).await;
    until(&mut ann, &mut by_ann, drawn).await;
    // A creative client brings the same map.
    let map = DataComponent::MapId { value: VarInt(by_ann.id) };
    bob.set_creative_stack(40, item("filled_map"), 1, vec![map])
        .await
        .unwrap();
    instance.command("tp Bob 20.5 63 -10.5");
    let player = registry_id("map_decoration_type", "player");
    until(&mut bob, &mut by_bob, |p| marked(p) == [player, player]).await;
    let both = |p: &MapPicture| {
        let mut at: Vec<(i8, i8)> = p.markers.iter().map(|m| (m.x, m.y)).collect();
        at.sort_unstable();
        at == [(1, 1), (41, -20)]
    };
    until(&mut ann, &mut by_ann, both).await;
    instance.shutdown().await;
}
