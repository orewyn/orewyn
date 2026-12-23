//! The example lucky block plugin: four sponges on a flat world, and what
//! comes out of them.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, Dir};
use common::worlds::{join, seen};
use orewyn::{Instance, WorldProviders};
use orewyn_config::Config;
use orewyn_testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn_testclient::{Seen, TestClient};

const WORLDS: &str = "[worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 2\n\
    [worlds.\"orewyn:lobby\"]\ngenerator = \"example:flat\"\n";

/// The lucky block east of the middle, on the flat ground.
const LUCKY: [i32; 3] = [3, 63, 0];

/// An instance with `settings` for the plugin, and a player who sees the lucky blocks. The
/// instance watches the plugin directory, so the caller keeps it.
async fn start(settings: &str) -> (Instance, TestClient, Dir) {
    let dir = plugins::examples_of(&["orewyn_example_lucky_block", "orewyn_example_flat"])
        .set(
            "example:lucky-block",
            "scope = \"world\"\nworlds = [\"orewyn:lobby\"]",
        )
        .settings("example:lucky-block", settings);
    let config = Config::from_toml(&plugins::config_text(&dir, WORLDS)).unwrap();
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    for _ in 0..50 {
        seen(&mut ann, 200).await;
        if name(&ann, LUCKY) == "sponge" {
            return (instance, ann, dir);
        }
    }
    panic!("no lucky block appeared");
}

/// An opened block that comes back. Long enough that it cannot come back while a test still
/// looks at it: a loaded instance runs the ticks it owes in a burst.
const REFILL: &str = "refill-seconds = \"10\"";

/// Waits until the lucky block is back, however long its ticks take.
async fn refilled(client: &mut TestClient) {
    for _ in 0..300 {
        seen(client, 200).await;
        if name(client, LUCKY) == "sponge" {
            return;
        }
    }
    panic!("the lucky block did not come back");
}

/// The name of the block the client holds at a position, without its namespace.
fn name(client: &TestClient, [x, y, z]: [i32; 3]) -> String {
    let registry = common::flat::registry();
    let state = client.block_at(x, y, z);
    ["air", "sponge", "stone", "gold_block", "glass"]
        .into_iter()
        .find(|n| registry.state_id(&format!("minecraft:{n}"), &[]) == state)
        .unwrap_or("unknown")
        .to_owned()
}

async fn punch(client: &mut TestClient, at: [i32; 3]) -> Vec<Seen> {
    client
        .dig(PlayerActionKind::StartDestroyBlock, at, BlockFace::Up, 1)
        .await
        .unwrap();
    seen(client, 800).await
}

fn said(got: &[Seen], text: &str) -> bool {
    got.iter()
        .any(|s| matches!(s, Seen::Message(m) if m == text))
}

#[tokio::test]
async fn a_punched_lucky_block_pays_out_once_and_comes_back() {
    let (instance, mut ann, _dir) = start(&format!("outcome = \"jackpot\", {REFILL}")).await;
    let got = punch(&mut ann, LUCKY).await;
    assert!(said(&got, "Jackpot! A pile of gold."), "{got:?}");
    assert_eq!(name(&ann, LUCKY), "gold_block");
    assert_eq!(name(&ann, [3, 64, 0]), "gold_block");
    // Opened: a second punch gives nothing until it is back.
    let got = punch(&mut ann, LUCKY).await;
    assert!(!said(&got, "Jackpot! A pile of gold."), "{got:?}");
    refilled(&mut ann).await;
    assert_eq!(name(&ann, [3, 64, 0]), "air");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_right_click_opens_a_cage_around_the_player_that_opens_again() {
    let (instance, mut ann, _dir) = start(&format!("outcome = \"cage\", {REFILL}")).await;
    ann.use_item_on(LUCKY, BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut ann, 800).await;
    let inside = got
        .iter()
        .any(|s| matches!(s, Seen::Teleport { position, .. } if *position == (3.5, 63.0, 0.5)));
    assert!(inside, "{got:?}");
    assert_eq!(name(&ann, LUCKY), "air");
    for wall in [[2, 63, 0], [4, 64, 1], [3, 65, 0]] {
        assert_eq!(name(&ann, wall), "glass", "{wall:?}");
    }
    refilled(&mut ann).await;
    assert_eq!(name(&ann, [2, 63, 0]), "air");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_other_outcomes_happen_to_the_player() {
    let outcomes = [
        ("wings", "You may fly now: press jump twice."),
        ("sky", "Lucky blocks can throw."),
        ("dud", "An empty lucky block. Try another."),
    ];
    for (outcome, message) in outcomes {
        let (instance, mut ann, _dir) = start(&format!("outcome = \"{outcome}\"")).await;
        let got = punch(&mut ann, LUCKY).await;
        assert!(said(&got, message), "{outcome}: {got:?}");
        assert_eq!(name(&ann, LUCKY), "air", "{outcome}");
        let thrown = got
            .iter()
            .any(|s| matches!(s, Seen::Teleport { position, .. } if *position == (3.5, 83.0, 0.5)));
        assert_eq!(thrown, outcome == "sky", "{got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn any_other_block_stays_and_a_random_block_still_opens() {
    let (instance, mut ann, _dir) = start("").await;
    let ground = [1, 62, 1];
    punch(&mut ann, ground).await;
    assert_eq!(name(&ann, ground), "stone");
    let got = punch(&mut ann, LUCKY).await;
    assert!(
        got.iter().any(|s| matches!(s, Seen::Title { .. })),
        "{got:?}"
    );
    instance.shutdown().await;
}
