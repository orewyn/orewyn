//! Filled maps: what a client sees of the map that it holds, against vanilla's recording of
//! the same blocks (`cargo xtask map-record`, ADR-0672).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{MapPicture, Seen, TestClient};
use serde_json::Value;

use crate::common;

use common::building::{joined, registry_id, start, world};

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
