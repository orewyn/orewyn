//! `orewyn:player/drop-item`, `pickup-item`, `consume-item` and `damage-item`: plugins hear
//! them and refuse them (issues #514 and
//! #799).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::Stack;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, ContainerInput, InteractionHand, PlayerActionKind,
};

use crate::bows::shoot;
use crate::common;
use crate::enchanted_tools::{UNBREAKING, equip};
use common::building::{dig, item, providers, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::join;

/// Instance, world and region scope.
const SCOPES: [&str; 3] = ["", "scope = \"world\"", "scope = \"region\""];

/// The block beside the player, within its reach for items, and the floor under it.
const BESIDE: [i32; 3] = [1, 63, 0];
const FLOOR: [i32; 3] = [2, 62, 0];

/// Ann in a survival world, with only the plugin `id`.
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
    ann.wait(300).await;
    (instance, ann, dir)
}

fn damaged(name: &str, damage: i32) -> Option<Stack> {
    some(name, 1).map(|s| Stack { damage, ..s })
}

/// The drop key, then a click outside the screen with the stack on the cursor.
async fn throw_twice(ann: &mut Player) -> Vec<String> {
    dig(&mut ann.client, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    let mut told = ann.wait(500).await;
    ann.pick(36).await;
    ann.click(0, -999, 0, ContainerInput::Pickup).await;
    told.extend(ann.wait(500).await);
    told
}

/// Breaks a torch beside Ann, whose item then lies in reach.
async fn break_torch(instance: &Instance, ann: &mut Player) -> Vec<String> {
    instance.command("setblock 1 63 0 torch");
    ann.wait(300).await;
    let start = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, start, BESIDE, 1).await;
    // Onto the item, which may have slid away from the block.
    ann.client.move_to(1.5, 63.0, 0.5).await.unwrap();
    ann.wait(1_500).await
}

/// Lights a fire on the floor, which costs the flint and steel one durability.
async fn strike(ann: &mut Player) -> Vec<String> {
    let face = BlockFace::Up;
    ann.client.use_item_on(FLOOR, face, 3).await.unwrap();
    ann.wait(1_000).await
}

/// Shoots the bow, or throws the trident, into the floor at Ann's feet, and waits until it
/// could have been picked up.
async fn at_her_feet(instance: &Instance, ann: &mut Player, weapon: &str) -> Vec<String> {
    instance.command("clear Ann");
    instance.command(&format!("give Ann {weapon}"));
    ann.until(|p| p.own.at(36) == some(weapon, 1)).await;
    if weapon == "bow" {
        instance.command("give Ann arrow");
        ann.until(|p| p.own.total(item("arrow")) == 1).await;
    }
    shoot(&mut ann.client, (180.0, 80.0), 700).await;
    ann.wait(1_500).await
}

/// Throws a trident that Unbreaking almost always spares: only a throw that wears it raises
/// an event. At this level a throw wears one time in 256, so three in a row all but never do.
async fn spared_throws(instance: &Instance, ann: &mut Player, scope: &str) {
    instance.command("clear Ann");
    ann.until(|p| p.own.at(36).is_none()).await;
    equip(instance, ann, 36, "trident", (UNBREAKING, 255), 0).await;
    let mut told = Vec::new();
    for _ in 0..3 {
        shoot(&mut ann.client, (180.0, 80.0), 700).await;
        told.extend(ann.wait(1_500).await);
    }
    let count = |start: &str| told.iter().filter(|m| m.starts_with(start)).count();
    assert_eq!(count("pickup minecraft:trident"), 3, "{scope} {told:?}");
    let wear = ann.own.at(36).map(|s| s.damage);
    assert_eq!(
        wear,
        i32::try_from(count("damage ")).ok(),
        "{scope} {told:?}"
    );
    assert!(wear < Some(3), "{scope} {told:?}");
}

async fn drink(ann: &mut Player) -> Vec<String> {
    let hand = InteractionHand::MainHand;
    ann.client.use_item(hand, (0.0, 0.0), 2).await.unwrap();
    // Drinking takes 32 ticks.
    ann.wait(3_000).await
}

#[tokio::test]
async fn a_refused_item_is_not_dropped_picked_up_consumed_or_damaged() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:items-stop", scope).await;
        instance.command("give Ann diamond 5");
        ann.until(|p| p.own.at(36).is_some()).await;
        throw_twice(&mut ann).await;
        // The cancel keeps what the click would have thrown on the cursor.
        assert_eq!(ann.own.cursor, some("diamond", 5), "{scope}");
        ann.pick(36).await;
        ann.wait(300).await;
        assert_eq!(ann.own.at(36), some("diamond", 5), "{scope}");

        break_torch(&instance, &mut ann).await;
        assert!(ann.collected.is_empty(), "{scope}");
        assert_eq!(ann.own.total(item("torch")), 0, "{scope}");

        instance.command("clear Ann");
        instance.command("give Ann milk_bucket");
        ann.until(|p| p.own.at(36) == some("milk_bucket", 1)).await;
        drink(&mut ann).await;
        assert_eq!(ann.own.at(36), some("milk_bucket", 1), "{scope}");
        assert_eq!(ann.own.total(item("bucket")), 0, "{scope}");

        instance.command("clear Ann");
        instance.command("give Ann flint_and_steel");
        ann.until(|p| p.own.at(36) == some("flint_and_steel", 1))
            .await;
        strike(&mut ann).await;
        assert_eq!(ann.own.at(36), some("flint_and_steel", 1), "{scope}");

        for weapon in ["bow", "trident"] {
            at_her_feet(&instance, &mut ann, weapon).await;
            assert!(ann.collected.is_empty(), "{weapon} {scope}");
        }
        assert_eq!(ann.own.total(item("arrow")), 0, "{scope}");
        assert_eq!(ann.own.total(item("trident")), 0, "{scope}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn an_allowed_item_is_dropped_picked_up_consumed_and_damaged() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:items-see", scope).await;
        instance.command("give Ann diamond 5");
        ann.until(|p| p.own.at(36).is_some()).await;
        let told = throw_twice(&mut ann).await;
        assert!(
            told.iter().any(|m| m == "drop minecraft:diamond 1"),
            "{told:?}"
        );
        assert!(
            told.iter().any(|m| m == "drop minecraft:diamond 4"),
            "{told:?}"
        );
        assert_eq!(ann.own.total(item("diamond")), 0, "{scope}");
        assert_eq!(ann.own.cursor, None, "{scope}");

        let told = break_torch(&instance, &mut ann).await;
        assert!(
            told.iter().any(|m| m == "pickup minecraft:torch 1"),
            "{told:?}"
        );
        assert_eq!(ann.own.total(item("torch")), 1, "{scope}");

        instance.command("clear Ann");
        instance.command("give Ann milk_bucket");
        ann.until(|p| p.own.at(36) == some("milk_bucket", 1)).await;
        let told = drink(&mut ann).await;
        assert!(
            told.iter().any(|m| m == "consume minecraft:milk_bucket"),
            "{told:?}"
        );
        assert_eq!(ann.own.at(36), some("bucket", 1), "{scope}");

        instance.command("clear Ann");
        instance.command("give Ann flint_and_steel");
        ann.until(|p| p.own.at(36) == some("flint_and_steel", 1))
            .await;
        let told = strike(&mut ann).await;
        let line = "damage minecraft:flint_and_steel 1 false";
        assert!(told.iter().any(|m| m == line), "{told:?}");
        assert_eq!(ann.own.at(36), damaged("flint_and_steel", 1), "{scope}");

        let told = at_her_feet(&instance, &mut ann, "bow").await;
        assert!(
            told.iter().any(|m| m == "pickup minecraft:arrow 1"),
            "{told:?}"
        );
        assert_eq!(ann.own.total(item("arrow")), 1, "{scope}");

        let told = at_her_feet(&instance, &mut ann, "trident").await;
        for line in [
            "damage minecraft:trident 1 false",
            "pickup minecraft:trident 1",
        ] {
            assert!(told.iter().any(|m| m == line), "{told:?}");
        }
        assert_eq!(ann.own.at(36), damaged("trident", 1), "{scope}");

        spared_throws(&instance, &mut ann, scope).await;
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_thrown_trident_is_unworn_when_its_damage_is_refused() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:items-unworn", scope).await;
        at_her_feet(&instance, &mut ann, "trident").await;
        assert_eq!(ann.own.at(36), some("trident", 1), "{scope}");
        instance.shutdown().await;
    }
}
