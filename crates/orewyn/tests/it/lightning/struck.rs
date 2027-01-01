//! What a bolt leaves of the blocks around it, as clients see it, and the stage that
//! every strike of a case starts from.

use crate::common::clock;
use crate::common::clock::InGame;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::vanilla::worldgen::features::StateRegistry;
use serde_json::Value;

use super::{cases, list, position};
use crate::common::building::{joined, world};
use crate::common::scene;

/// Where the strike of a case is moved to: on the ground of the test world.
pub(super) const BOLT: [i32; 3] = [0, 63, 0];
/// A position of a case in the test world.
pub(super) fn moved(case: &Value, at: &Value) -> [i32; 3] {
    let (at, strike) = (position(at), position(&case["strike"]));
    [0, 1, 2].map(|i| at[i] - strike[i] + BOLT[i])
}

/// An instance set up as the case wants, and one who watches from out of reach.
pub(super) async fn stage(case: &Value) -> (Instance, TestClient) {
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let difficulty = case["difficulty"].as_str().unwrap();
    scene::difficulty(&instance, difficulty);
    scene::gamerule(&instance, "spawn_monsters", false);
    let fire = if case["fire"] == true { -1 } else { 0 };
    scene::gamerule(&instance, "fire_spread_radius_around_player", fire);
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 10.5).await.unwrap();
    (instance, ann)
}

pub(super) fn bolt(instance: &Instance) {
    let [x, y, z] = BOLT;
    let at = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
    scene::summon(instance, "lightning_bolt", at, "");
}

/// The watched blocks of a case, each with its recorded state.
type Watched = Vec<([i32; 3], u32)>;

fn watched(states: &StateRegistry, case: &Value, recorded: &Value) -> Watched {
    let watch = list(case, "watch").iter();
    watch
        .zip(recorded.as_array().unwrap())
        .map(|(at, state)| {
            let state = states.parse(state.as_str().unwrap());
            (moved(case, at), state.expect("a known state"))
        })
        .collect()
}

/// Waits until the watched blocks are as recorded.
async fn shows(client: &mut TestClient, name: &Value, watched: &Watched) {
    let deadline = clock::now() + Duration::from_secs(10);
    let differs = |c: &TestClient| {
        watched
            .iter()
            .any(|&([x, y, z], state)| c.block_at(x, y, z) != Some(state))
    };
    while differs(client) {
        let got: Vec<_> = watched
            .iter()
            .map(|&([x, y, z], _)| client.block_at(x, y, z))
            .collect();
        assert!(clock::now() < deadline, "{name}: {got:?}, want {watched:?}");
        client.seen_in(Duration::from_millis(50)).await.unwrap();
    }
}

#[tokio::test]
async fn blocks_take_a_strike_as_in_vanilla() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");
    let states = StateRegistry::load(Path::new(data)).unwrap();
    for (case, recorded) in cases("blocks") {
        let ticks = list(&recorded, "blocks");
        // Worked out before the strike: a rod lets go a moment after it.
        let first = watched(&states, &case, ticks.first().unwrap());
        let last = watched(&states, &case, ticks.last().unwrap());
        let (instance, mut ann) = stage(&case).await;
        for block in list(&case, "blocks") {
            let [x, y, z] = moved(&case, &block["at"]);
            let state = block["state"].as_str().unwrap();
            scene::block(&instance, [x, y, z], state);
        }
        ann.seen_in(Duration::from_millis(300)).await.unwrap();
        bolt(&instance);
        shows(&mut ann, &case["name"], &first).await;
        shows(&mut ann, &case["name"], &last).await;
        instance.shutdown().await;
    }
}
