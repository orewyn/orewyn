//! `orewyn:player/use-bucket` and `ignite`: plugins hear them and refuse them (issue #849).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};

use crate::common;
use common::building::{providers, state_of, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::join;

/// Instance, world and region scope.
const SCOPES: [&str; 3] = ["", "scope = \"world\"", "scope = \"region\""];

const FLOOR: [i32; 3] = [2, 62, 0];
const ON_FLOOR: [i32; 3] = [2, 63, 0];
const SOGGY: &str = "oak_slab[waterlogged=true]";

/// Each use: the block that is there first, the item, the block that the use leaves, the
/// item that is left and what a plugin hears.
const USES: [(&str, &str, &str, &str, &str); 7] = [
    ("air", "water_bucket", "water", "bucket", "bucket"),
    // A waterlogged slab, as the water around a free source would flow back.
    (SOGGY, "bucket", "oak_slab", "water_bucket", "bucket"),
    (
        "water_cauldron[level=3]",
        "bucket",
        "cauldron",
        "water_bucket",
        "bucket",
    ),
    (
        "air",
        "flint_and_steel",
        "fire",
        "flint_and_steel",
        "ignite",
    ),
    ("air", "fire_charge", "fire", "", "ignite"),
    (
        "air",
        "powder_snow_bucket",
        "powder_snow",
        "bucket",
        "bucket",
    ),
    ("tnt", "flint_and_steel", "air", "flint_and_steel", "ignite"),
];

async fn ann_with(id: &str, scope: &str) -> (Instance, Player, plugins::Dir) {
    let dir = only(id, scope);
    let config = plugins::config(&dir, &world("survival", 0.5, None));
    common::logs::capture();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let (mut client, _) = join(&instance, "Ann").await;
    client.move_to(0.5, 63.0, 0.5).await.unwrap();
    let mut ann = Player::new(client);
    ann.wait(500).await;
    (instance, ann, dir)
}

/// Puts `there` on the floor and `name` in Ann's hand, and uses it: a bucket in the air, as
/// the vanilla client does, looking at where it pours or fills; the rest on a block.
async fn use_it(
    instance: &Instance,
    ann: &mut Player,
    there: &str,
    name: &str,
    sequence: i32,
) -> Vec<String> {
    instance.command(&format!("setblock 2 63 0 {there}"));
    instance.command("clear Ann");
    ann.until(|p| p.own.at(36).is_none()).await;
    instance.command(&format!("give Ann {name}"));
    ann.until(|p| p.own.at(36) == some(name, 1)).await;
    // Powder snow is poured onto the clicked block, as a block is placed.
    if name.ends_with("bucket") && !there.contains("cauldron") && !name.contains("snow") {
        // East, and down at the top of the floor or at the middle of the slab on it.
        let pitch = if there == "air" { 39.0 } else { 34.0 };
        let hand = InteractionHand::MainHand;
        let look = (-90.0, pitch);
        ann.client.use_item(hand, look, sequence).await.unwrap();
    } else {
        let block = if there == "air" { FLOOR } else { ON_FLOOR };
        let face = BlockFace::Up;
        ann.client.use_item_on(block, face, sequence).await.unwrap();
    }
    ann.until_acked(sequence).await
}

#[tokio::test]
async fn a_cancelled_use_keeps_the_blocks_and_the_item() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:build-stop", scope).await;
        for (sequence, (there, name, ..)) in (1..).zip(USES) {
            use_it(&instance, &mut ann, there, name, sequence).await;
            let seen = ann.client.block_at(2, 63, 0);
            assert_eq!(seen, state_of(there), "{scope} {name}");
            assert_eq!(ann.own.at(36), some(name, 1), "{scope} {name}");
        }
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_hears_each_use_and_lets_it_happen() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:build-see", scope).await;
        for (sequence, (there, name, leaves, left, heard)) in (1..).zip(USES) {
            let told = use_it(&instance, &mut ann, there, name, sequence).await;
            let expected = format!("{heard} minecraft:{name} 1");
            assert_eq!(told, [expected], "{scope} {name}");
            let seen = ann.client.block_at(2, 63, 0);
            // A fire may have aged by now.
            let aged = |age| seen == state_of(&format!("fire[age={age}]"));
            let left_behind = seen == state_of(leaves) || (leaves == "fire" && (1..16).any(aged));
            assert!(left_behind, "{scope} {name}: {seen:?}");
            let kept = (!left.is_empty()).then(|| some(left, 1)).flatten();
            // Flint and steel is worn by the use.
            let held = ann.own.at(36).map(|s| (s.item, s.count));
            assert_eq!(held, kept.map(|s| (s.item, s.count)), "{scope} {name}");
        }
        instance.shutdown().await;
    }
}
