//! Filled maps: what a client sees of the maps that it and others hold and hang.

use crate::common::clock::InGame;
use crate::common::scene;
use crate::common::scene::start;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;

use orewyn::protocol::{Nbt, NbtCompound, NbtList};
use orewyn::storage::anvil::read_gzip_nbt;
use orewyn::tools::testclient::protocol::VarInt;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, DataComponent, InteractionHand,
};
use orewyn::tools::testclient::{MapPicture, Seen, TestClient};

use crate::common;

use super::enchanting::write_gzip_nbt;
use common::building::{inventory, item, joined, registry_id, seen_until_ack};
use common::building::{start_plugins, world};
use common::inventory::some;
use common::mobs::spawned;
use common::plugins;
use common::worlds::{entity_kind, join, nothing_for, others_until, until as gather};

/// The colours of the drawing that the tests give a map, as whoever draws would leave them.
fn painting() -> Vec<u8> {
    (0..16_384_u32).map(|i| (i % 200) as u8 + 4).collect()
}

/// Writes the data of the map `id` of a save, and takes its ID.
pub(crate) fn write_map(save: &Path, id: i32, data: NbtCompound) {
    let last = NbtCompound::new().with("map", Nbt::Int(id));
    for (name, data) in [(format!("{id}.dat"), data), ("last_id.dat".into(), last)] {
        let root = NbtCompound::new().with("data", Nbt::Compound(data));
        let path = save.join("data/minecraft/maps").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        write_gzip_nbt(&path, &root);
    }
}

/// Writes `maps/<id>.dat` of a save as vanilla does.
pub(super) fn saved_map(save: &Path, id: i32, colors: &[u8], banners: Vec<NbtCompound>) {
    let banners = banners.into_iter().map(Nbt::Compound).collect();
    let data = NbtCompound::new()
        .with("banners", Nbt::List(NbtList::new(banners).unwrap()))
        .with("dimension", Nbt::String("orewyn:world".into()))
        .with("xCenter", Nbt::Int(0))
        .with("zCenter", Nbt::Int(0))
        .with(
            "colors",
            Nbt::ByteArray(colors.iter().map(|c| c.cast_signed()).collect()),
        );
    write_map(save, id, data);
}

/// A creative client's filled map of the ID `id`.
pub(super) async fn take_map(client: &mut TestClient, id: i32) {
    let map = DataComponent::MapId { value: VarInt(id) };
    client
        .set_creative_stack(36, item("filled_map"), 1, vec![map])
        .await
        .unwrap();
}

/// Ann's picture of the maps that reach her in the next `ms` milliseconds.
pub(super) async fn watch(client: &mut TestClient, picture: &mut MapPicture, ms: u64) {
    for seen in client.seen_in(Duration::from_millis(ms)).await.unwrap() {
        if let Seen::MapData(update) = seen {
            picture.apply(&update);
        }
    }
}

/// Gives Ann an empty map, which she uses.
async fn use_map(instance: &Instance, ann: &mut TestClient) {
    scene::give(instance, "Ann", "map", 1);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let held = |got: &[Seen]| inventory(got).and_then(|s| s.at(36)) == some("map", 1);
    assert!(held(&gather(ann, read, held).await));
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
}

/// Watches until `done` holds of the picture.
pub(crate) async fn until(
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
pub(super) fn marked(picture: &MapPicture) -> Vec<i32> {
    let mut kinds: Vec<i32> = picture
        .markers
        .iter()
        .map(|m| m.decoration_type.0)
        .collect();
    kinds.sort_unstable();
    kinds
}

fn drawn(picture: &MapPicture) -> bool {
    picture.colors == painting()
}

/// The colours of `maps/0.dat` of the save.
pub(super) fn saved_colors(save: &Path) -> Vec<u8> {
    let path = save.join("data/minecraft/maps/0.dat");
    let root = read_gzip_nbt(&path).unwrap();
    let data = root.get("data").and_then(Nbt::as_compound).unwrap();
    let Some(Nbt::ByteArray(colors)) = data.get("colors") else {
        panic!("no colours: {data:?}");
    };
    colors.iter().map(|c| c.cast_unsigned()).collect()
}

#[tokio::test]
async fn a_plugin_makes_the_new_map_of_a_used_empty_map() {
    let dir = tempfile::tempdir().unwrap();
    let plugin = scene::add(plugins::package_of("orewyn_test_maps"));
    let config = world("survival", 0.5, Some(dir.path()));
    let instance = start_plugins(&plugin, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    use_map(&instance, &mut ann).await;
    let player = registry_id("map_decoration_type", "player");
    let mut picture = MapPicture::default();
    until(&mut ann, &mut picture, |p| marked(p) == [player]).await;
    assert_eq!(picture.id, 0);
    assert!(picture.colors.iter().all(|c| *c == 0));
    // Nothing changes, so nothing is sent again.
    nothing_for(&mut ann, 1_000, |s| matches!(s, Seen::MapData(_))).await;
    instance.shutdown().await;
    assert_eq!(saved_colors(dir.path()), picture.colors);
}

#[tokio::test]
async fn without_a_plugin_a_used_empty_map_makes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(dir.path()));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    use_map(&instance, &mut ann).await;
    // The use has sequence 1.
    let seen = seen_until_ack(&mut ann, 1).await;
    assert!(!seen.iter().any(|s| matches!(s, Seen::MapData(_))));
    nothing_for(&mut ann, 1_000, |s| matches!(s, Seen::MapData(_))).await;
    instance.shutdown().await;
    assert!(!dir.path().join("data/minecraft/maps/0.dat").exists());
}

#[tokio::test]
async fn a_framed_map_marks_its_frame_for_everyone_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    saved_map(dir.path(), 0, &painting(), Vec::new());
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut held = MapPicture::default();
    take_map(&mut ann, 0).await;
    until(&mut ann, &mut held, drawn).await;
    // Bob has no map and is told of none.
    let mut bob = joined(&instance, "Bob").await;
    let mut seen_by_bob = MapPicture::default();
    nothing_for(&mut bob, 1_000, |s| matches!(s, Seen::MapData(_))).await;
    // Ann hangs a frame on the floor and puts the map in it.
    ann.set_creative_slot(37, item("item_frame")).await.unwrap();
    ann.select_slot(1).await.unwrap();
    ann.use_item_on([1, 62, 2], BlockFace::Up, 2).await.unwrap();
    others_until(&mut ann, |got| spawned(got, "item_frame") > 0).await;
    let frame = ann.entity_of_kind(entity_kind("item_frame")).unwrap();
    ann.select_slot(0).await.unwrap();
    ann.use_entity(frame, InteractionHand::MainHand)
        .await
        .unwrap();
    let kind = registry_id("map_decoration_type", "frame");
    let framed = |p: &MapPicture| marked(p).contains(&kind) && drawn(p);
    until(&mut bob, &mut seen_by_bob, framed).await;
    assert_eq!(seen_by_bob.id, 0);
    drop((ann, bob));
    instance.shutdown().await;
    assert_eq!(saved_colors(dir.path()), painting());

    // After a restart, the frame shows the map as the save has it.
    let instance = start(&config, "stone").await;
    // Not `joined`, which drops what comes with the chunks: the map is sent only once.
    let (mut cy, _) = join(&instance, "Cy").await;
    let mut after = MapPicture::default();
    until(&mut cy, &mut after, framed).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn holders_of_one_map_see_each_other() {
    let dir = tempfile::tempdir().unwrap();
    saved_map(dir.path(), 0, &painting(), Vec::new());
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let mut by_ann = MapPicture::default();
    let mut by_bob = MapPicture::default();
    take_map(&mut ann, 0).await;
    take_map(&mut bob, 0).await;
    scene::teleport(&instance, "Bob", [20.5, 63.0, -10.5]);
    let both = |p: &MapPicture| {
        let mut at: Vec<(i8, i8)> = p.markers.iter().map(|m| (m.x, m.y)).collect();
        at.sort_unstable();
        at == [(1, 1), (41, -20)] && drawn(p)
    };
    until(&mut ann, &mut by_ann, both).await;
    until(&mut bob, &mut by_bob, both).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_map_shows_the_banners_that_its_file_marks() {
    let dir = tempfile::tempdir().unwrap();
    let name = NbtCompound::new().with("text", Nbt::String("Home".into()));
    let banner = NbtCompound::new()
        .with("pos", Nbt::IntArray(vec![10, 64, -6]))
        .with("color", Nbt::String("red".into()))
        .with("name", Nbt::Compound(name));
    saved_map(dir.path(), 0, &painting(), vec![banner]);
    let instance = start(&world("creative", 0.5, Some(dir.path())), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    take_map(&mut ann, 0).await;
    let kind = registry_id("map_decoration_type", "banner_red");
    let named = |p: &MapPicture| {
        let found = p.markers.iter().find(|m| m.decoration_type.0 == kind);
        found.is_some_and(|m| (m.x, m.y, m.rot) == (20, -11, 8) && m.name.is_some())
    };
    let mut picture = MapPicture::default();
    until(&mut ann, &mut picture, named).await;
    instance.shutdown().await;
}
