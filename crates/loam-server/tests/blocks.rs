//! Players break and place blocks in creative and survival mode: the other players see it, a
//! plugin can cancel it, and it survives a restart (milestone 0.2.1).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::clients::only;
use common::flat::{Flat, registry};
use common::plugins;
use common::worlds::{join, seen};
use loam_config::Config;
use loam_server::{Instance, WorldProviders};
use loam_testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use loam_testclient::{Seen, TestClient};
use loam_vanilla_gen::features::StateRegistry;

/// The first hotbar slot of the inventory.
const HOTBAR: i16 = 36;

/// The ID of an item in the registry of the data generator.
fn item(name: &str) -> i32 {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/registries.json"
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let id = &report["minecraft:item"]["entries"][format!("minecraft:{name}")]["protocol_id"];
    i32::try_from(id.as_i64().unwrap()).unwrap()
}

/// The default state of a block.
fn state(name: &str) -> Option<u32> {
    registry().state_id(&format!("minecraft:{name}"), &[])
}

/// A state with properties, such as `oak_door[half=upper]`; the others have their defaults.
fn state_of(text: &str) -> Option<u32> {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");
    let states = StateRegistry::load(Path::new(data)).unwrap();
    states.parse(&format!("minecraft:{text}"))
}

/// Stone, or `ground`, up to y = 62.
fn providers(ground: &str) -> WorldProviders {
    let flat = Arc::new(Flat {
        bedrock: state("bedrock").unwrap(),
        stone: state(ground).unwrap(),
    });
    WorldProviders::default().generator("test:flat", flat)
}

fn world(mode: &str, spawn: f64, storage: Option<&Path>) -> String {
    let storage = storage.map_or_else(String::new, |p| {
        format!("storage = \"vanilla:anvil\"\npath = {:?}\n", p.display())
    });
    format!(
        "game-mode = \"{mode}\"\n[worlds]\nview-distance = 2\n[worlds.\"loam:world\"]\n\
         generator = \"test:flat\"\nspawn = [{spawn}, 63.0, 0.5]\n{storage}"
    )
}

async fn start(extra: &str, ground: &str) -> Instance {
    common::logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{extra}"
    );
    let config = Config::from_toml(&text).expect("test config");
    Instance::start_full(&config, Vec::new(), None, &providers(ground))
        .await
        .expect("instance starts")
}

async fn joined(instance: &Instance, name: &str) -> TestClient {
    let (mut client, _) = join(instance, name).await;
    let got = client
        .wait_for_chunks(25, Duration::from_secs(30))
        .await
        .unwrap();
    assert!(got, "{:#?}", common::logs::lines());
    client
}

/// The highest sequence number that the instance acknowledged in the next `ms` milliseconds.
async fn acked(client: &mut TestClient, ms: u64) -> Option<i32> {
    let got = seen(client, ms).await;
    got.iter()
        .filter_map(|s| match s {
            Seen::BlockAck(n) => Some(*n),
            _ => None,
        })
        .max()
}

async fn dig(client: &mut TestClient, stage: PlayerActionKind, at: [i32; 3], sequence: i32) {
    client
        .dig(stage, at, BlockFace::Up, sequence)
        .await
        .unwrap();
}

/// Uses one `item` of the creative hotbar on the top face of the block at `at`.
async fn place(client: &mut TestClient, name: &str, at: [i32; 3], sequence: i32) {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    client
        .use_item_on(at, BlockFace::Up, sequence)
        .await
        .unwrap();
}

fn assert_blocks(client: &TestClient, want: &[([i32; 3], Option<u32>)]) {
    for ([x, y, z], state) in want {
        assert_eq!(client.block_at(*x, *y, *z), *state, "at {x} {y} {z}");
    }
}

#[tokio::test]
async fn creative_building_is_seen_by_others_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [2, 62, 0], 1).await;
    place(&mut ann, "stone", [3, 62, 0], 2).await;
    place(&mut ann, "oak_door", [0, 62, 3], 3).await;
    place(&mut ann, "stone", [-3, 62, 0], 4).await;
    place(&mut ann, "torch", [-3, 63, 0], 5).await;
    assert_eq!(acked(&mut ann, 800).await, Some(5));
    seen(&mut bob, 800).await;
    let built = [
        ([2, 62, 0], state("air")),
        ([3, 63, 0], state("stone")),
        ([0, 63, 3], state_of("oak_door[facing=south,half=lower]")),
        ([0, 64, 3], state_of("oak_door[facing=south,half=upper]")),
        ([-3, 64, 0], state("torch")),
    ];
    assert_blocks(&ann, &built);
    assert_blocks(&bob, &built);

    // Without its support the torch breaks, and without one half the door does.
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [-3, 63, 0],
        6,
    )
    .await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [0, 64, 3], 7).await;
    assert_eq!(acked(&mut ann, 800).await, Some(7));
    seen(&mut bob, 800).await;
    let broken = [
        ([-3, 63, 0], state("air")),
        ([-3, 64, 0], state("air")),
        ([0, 63, 3], state("air")),
        ([0, 64, 3], state("air")),
    ];
    assert_blocks(&bob, &broken);
    drop((ann, bob));
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    assert_blocks(&ann, &broken);
    assert_blocks(&ann, &built[..2]);
    instance.shutdown().await;
}

#[tokio::test]
async fn survival_digging_takes_the_break_time() {
    let instance = start(&world("survival", 0.5, None), "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    let at = [2, 62, 0];
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, at, 1).await;
    dig(&mut ann, PlayerActionKind::StopDestroyBlock, at, 2).await;
    assert_eq!(acked(&mut ann, 600).await, Some(2));
    assert_blocks(&ann, &[(at, state("dirt"))]);

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, at, 3).await;
    // Dirt takes 15 ticks by hand.
    seen(&mut ann, 1_000).await;
    dig(&mut ann, PlayerActionKind::StopDestroyBlock, at, 4).await;
    assert_eq!(acked(&mut ann, 600).await, Some(4));
    assert_blocks(&ann, &[(at, state("air"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_a_dig_and_a_placement() {
    common::logs::capture();
    // `test:hands` cancels what happens at x > 50.
    let dir = only("test:hands", "");
    let config = plugins::config(&dir, &world("creative", 50.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [52, 62, 0],
        1,
    )
    .await;
    place(&mut ann, "stone", [52, 62, 1], 2).await;
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [48, 62, 0],
        3,
    )
    .await;
    place(&mut ann, "stone", [48, 62, 2], 4).await;
    assert_eq!(acked(&mut ann, 800).await, Some(4));
    let (air, stone) = (state("air"), state("stone"));
    assert_blocks(
        &ann,
        &[
            ([52, 62, 0], stone),
            ([52, 63, 1], air),
            ([48, 62, 0], air),
            ([48, 63, 2], stone),
        ],
    );
    instance.shutdown().await;
}
