//! What plugins draw on maps: what each client sees of it and what the save keeps.

use std::time::Duration;

use crate::common::clock::InGame;
use orewyn::tools::testclient::protocol::generated::types::MapColorPatch;
use orewyn::tools::testclient::{MapPicture, Seen, TestClient};

use super::maps::{marked, saved_colors, saved_map, take_map, until};
use crate::common;
use common::building::{joined, registry_id, start, start_plugins, world};
use common::plugins;
use common::worlds::{nothing_for, until as gather};

/// The pixel in the north-west corner of the square that the plugin draws.
const CORNER: usize = 20 * 128 + 10;

fn shows(color: u8) -> impl Fn(&MapPicture) -> bool {
    move |p: &MapPicture| p.colors[CORNER] == color && p.colors[CORNER + 3 * 128 + 3] == color
}

/// The size of each rectangle of pixels that reaches a client until one has `color` at the
/// corner of the square.
async fn patches(client: &mut TestClient, picture: &mut MapPicture, color: u8) -> Vec<(u8, u8)> {
    let mut sizes = Vec::new();
    for _ in 0..150 {
        let wait = Duration::from_millis(200);
        for seen in client.seen_in(wait).await.unwrap() {
            let Seen::MapData(update) = seen else {
                continue;
            };
            picture.apply(&update);
            if let MapColorPatch::Patch { width, height, .. } = update.colors {
                sizes.push((width, height));
            }
        }
        if shows(color)(picture) {
            return sizes;
        }
    }
    panic!("{:#?}", common::logs::lines());
}

#[tokio::test]
async fn a_plugin_draws_for_everyone_and_for_one_player_and_sends_only_what_changed() {
    let dir = tempfile::tempdir().unwrap();
    saved_map(dir.path(), 0, &vec![4; 16_384], Vec::new());
    let plugin = plugins::package_of("orewyn_test_maps");
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start_plugins(&plugin, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let mut by_ann = MapPicture::default();
    let mut by_bob = MapPicture::default();
    take_map(&mut ann, 0).await;
    take_map(&mut bob, 0).await;
    until(&mut ann, &mut by_ann, shows(4)).await;
    until(&mut bob, &mut by_bob, shows(4)).await;

    ann.command("paint 0 18").await.unwrap();
    assert_eq!(patches(&mut ann, &mut by_ann, 18).await, [(4, 4)]);
    until(&mut bob, &mut by_bob, shows(18)).await;

    ann.command("tint Bob 0 30").await.unwrap();
    assert_eq!(patches(&mut bob, &mut by_bob, 30).await, [(4, 4)]);
    until(&mut ann, &mut by_ann, shows(18)).await;
    // What is drawn under one player's pixels does not show through them.
    ann.command("paint 0 22").await.unwrap();
    until(&mut ann, &mut by_ann, shows(22)).await;
    until(&mut bob, &mut by_bob, shows(30)).await;
    // Colour 0 takes them away again.
    ann.command("tint Bob 0 0").await.unwrap();
    until(&mut bob, &mut by_bob, shows(22)).await;

    ann.command("flag 0").await.unwrap();
    let cross = registry_id("map_decoration_type", "red_x");
    let flagged = |p: &MapPicture| {
        marked(p) == [cross] && p.markers.iter().all(|m| m.rot == 8 && m.name.is_some())
    };
    until(&mut bob, &mut by_bob, flagged).await;
    drop((ann, bob));
    instance.shutdown().await;
    let saved = saved_colors(dir.path());
    assert_eq!((saved[CORNER], saved[0]), (22, 4));
}

#[tokio::test]
async fn a_canvas_joins_two_maps_into_one_picture() {
    let dir = tempfile::tempdir().unwrap();
    saved_map(dir.path(), 0, &vec![0; 16_384], Vec::new());
    saved_map(dir.path(), 1, &vec![0; 16_384], Vec::new());
    let plugin = plugins::package_of("orewyn_test_maps");
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start_plugins(&plugin, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    for (id, edge) in [(0, 127), (1, 0)] {
        take_map(&mut ann, id).await;
        let mut picture = MapPicture::default();
        until(&mut ann, &mut picture, |p| p.id == id).await;
        ann.command("picture 0 1").await.unwrap();
        until(&mut ann, &mut picture, |p| p.colors[edge] == 18).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_map_that_a_player_put_away_sends_nothing_more() {
    let dir = tempfile::tempdir().unwrap();
    saved_map(dir.path(), 0, &vec![0; 16_384], Vec::new());
    saved_map(dir.path(), 1, &vec![0; 16_384], Vec::new());
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    take_map(&mut ann, 0).await;
    until(&mut ann, &mut MapPicture::default(), |p| p.id == 0).await;
    // The old map had a marker of Ann, which would go with a last update. Several swaps,
    // since a swap falls anywhere between two looks at the item frames.
    for id in [1, 0].repeat(5) {
        take_map(&mut ann, id).await;
        let read = async |c: &mut TestClient, time| c.seen_for(time).await;
        let of_id = |s: &Seen| matches!(s, Seen::MapData(u) if u.map_id.0 == id);
        let seen = gather(&mut ann, read, |got| got.iter().any(of_id)).await;
        let ids: Vec<i32> = seen
            .iter()
            .filter_map(|s| match s {
                Seen::MapData(update) => Some(update.map_id.0),
                _ => None,
            })
            .collect();
        let new = ids.iter().skip_while(|&&i| i != id);
        assert!(
            ids.contains(&id) && new.clone().all(|&i| i == id),
            "{id}: {ids:?}"
        );
        let old = |s: &Seen| matches!(s, Seen::MapData(u) if u.map_id.0 != id);
        nothing_for(&mut ann, 600, old).await;
    }
    instance.shutdown().await;
}
