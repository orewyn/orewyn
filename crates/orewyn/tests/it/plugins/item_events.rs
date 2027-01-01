//! `orewyn:player/drop-item`, `pickup-item`, `consume-item` and `damage-item`: plugins hear
//! them and refuse them (issues #514 and
//! #799).

use crate::common::clock;
use crate::common::clock::hurry;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::Stack;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, ContainerInput, InteractionHand, PlayerActionKind,
};

use crate::bows::shoot;
use crate::common;
use crate::enchanted_tools::{UNBREAKING, equip};
use common::building::{dig, item, standing, start_plugins, state_of, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;

/// The block beside the player, within its reach for items, and the floor under it.
const BESIDE: [i32; 3] = [1, 63, 0];
const FLOOR: [i32; 3] = [2, 62, 0];

/// Ann in a survival world, with only the plugin `id`.
async fn ann_with(id: &str) -> (Instance, Player, plugins::Dir) {
    let dir = scene::add(only(id));
    common::logs::capture();
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let ann = standing(&instance, "Ann", 300).await;
    (instance, ann, dir)
}

fn damaged(name: &str, damage: i32) -> Option<Stack> {
    some(name, 1).map(|s| Stack { damage, ..s })
}

/// Listens until the client was told each of `lines`, and returns all it was told: what a
/// plugin hears can take longer than any fixed wait on a busy machine.
async fn hear(ann: &mut Player, lines: &[&str]) -> Vec<String> {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut told = Vec::new();
    while !lines.iter().all(|l| told.iter().any(|m| m == l)) {
        let logs = common::logs::lines;
        assert!(clock::now() < deadline, "{told:?} {:#?}", logs());
        told.extend(ann.wait(100).await);
    }
    told
}

async fn drop_key(ann: &mut Player) {
    dig(&mut ann.client, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
}

/// A click outside the screen with the stack on the cursor.
async fn click_outside(ann: &mut Player) {
    ann.pick(36).await;
    ann.click(0, -999, 0, ContainerInput::Pickup).await;
}

/// Breaks a torch beside Ann, whose item then lies in reach.
async fn break_torch(instance: &Instance, ann: &mut Player) {
    scene::block(instance, [1, 63, 0], "torch");
    let torch = state_of("torch");
    let [x, y, z] = BESIDE;
    ann.until(|p| p.client.block_at(x, y, z) == torch).await;
    let start = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, start, BESIDE, 1).await;
    // Onto the item, which may have slid away from the block.
    ann.client.move_to(1.5, 63.0, 0.5).await.unwrap();
}

/// Lights a fire on the floor, which costs the flint and steel one durability.
async fn strike(ann: &mut Player) {
    let face = BlockFace::Up;
    ann.client.use_item_on(FLOOR, face, 3).await.unwrap();
}

/// Shoots the bow, or throws the trident, into the floor at Ann's feet.
async fn at_her_feet(instance: &Instance, ann: &mut Player, weapon: &str) {
    scene::clear(instance, "Ann");
    scene::stack(instance, "Ann", weapon);
    ann.until(|p| p.own.at(36) == some(weapon, 1)).await;
    if weapon == "bow" {
        scene::give(instance, "Ann", "arrow", 1);
        ann.until(|p| p.own.total(item("arrow")) == 1).await;
    }
    shoot(&mut ann.client, (180.0, 80.0), 700).await;
}

/// Throws a trident that Unbreaking almost always spares: only a throw that wears it raises
/// an event. At this level a throw wears one time in 256, so three in a row all but never do.
async fn spared_throws(instance: &Instance, ann: &mut Player) {
    scene::clear(instance, "Ann");
    ann.until(|p| p.own.at(36).is_none()).await;
    equip(instance, ann, 36, "trident", (UNBREAKING, 255), 0).await;
    let mut told = Vec::new();
    for _ in 0..3 {
        shoot(&mut ann.client, (180.0, 80.0), 700).await;
        told.extend(hear(ann, &["pickup minecraft:trident 1"]).await);
    }
    let count = |start: &str| told.iter().filter(|m| m.starts_with(start)).count();
    assert_eq!(count("pickup minecraft:trident"), 3, "{told:?}");
    let wear = i32::try_from(count("damage ")).unwrap();
    ann.until(|p| p.own.at(36).map(|s| s.damage) == Some(wear))
        .await;
    assert!(wear < 3, "{told:?}");
}

async fn drink(ann: &mut Player) {
    let hand = InteractionHand::MainHand;
    ann.client.use_item(hand, (0.0, 0.0), 2).await.unwrap();
}

#[tokio::test]
async fn a_refused_item_is_not_dropped_picked_up_consumed_or_damaged() {
    hurry();
    let (instance, mut ann, _dir) = ann_with("test:items-stop").await;
    scene::give(&instance, "Ann", "diamond", 5);
    ann.until(|p| p.own.at(36).is_some()).await;
    drop_key(&mut ann).await;
    ann.wait(500).await;
    click_outside(&mut ann).await;
    ann.wait(500).await;
    // The cancel keeps what the click would have thrown on the cursor.
    ann.until(|p| p.own.cursor == some("diamond", 5)).await;
    ann.pick(36).await;
    ann.until(|p| p.own.at(36) == some("diamond", 5)).await;

    break_torch(&instance, &mut ann).await;
    ann.stays(1_500, |p| {
        p.collected.is_empty() && p.own.total(item("torch")) == 0
    })
    .await;

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "milk_bucket", 1);
    ann.until(|p| p.own.at(36) == some("milk_bucket", 1)).await;
    drink(&mut ann).await;
    // Drinking takes 32 ticks.
    ann.stays(3_000, |p| {
        p.own.at(36) == some("milk_bucket", 1) && p.own.total(item("bucket")) == 0
    })
    .await;

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "flint_and_steel", 1);
    ann.until(|p| p.own.at(36) == some("flint_and_steel", 1))
        .await;
    strike(&mut ann).await;
    ann.stays(1_000, |p| p.own.at(36) == some("flint_and_steel", 1))
        .await;

    for weapon in ["bow", "trident"] {
        at_her_feet(&instance, &mut ann, weapon).await;
        // Nothing of either weapon is picked up.
        ann.stays(1_500, |p| p.collected.is_empty()).await;
    }
    assert_eq!(ann.own.total(item("arrow")), 0);
    assert_eq!(ann.own.total(item("trident")), 0);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_allowed_item_is_dropped_picked_up_consumed_and_damaged() {
    hurry();
    let (instance, mut ann, _dir) = ann_with("test:items-see").await;
    scene::give(&instance, "Ann", "diamond", 5);
    ann.until(|p| p.own.at(36).is_some()).await;
    drop_key(&mut ann).await;
    hear(&mut ann, &["drop minecraft:diamond 1"]).await;
    click_outside(&mut ann).await;
    hear(&mut ann, &["drop minecraft:diamond 4"]).await;
    ann.until(|p| p.own.total(item("diamond")) == 0 && p.own.cursor.is_none())
        .await;

    break_torch(&instance, &mut ann).await;
    hear(&mut ann, &["pickup minecraft:torch 1"]).await;
    ann.until(|p| p.own.total(item("torch")) == 1).await;

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "milk_bucket", 1);
    ann.until(|p| p.own.at(36) == some("milk_bucket", 1)).await;
    drink(&mut ann).await;
    hear(&mut ann, &["consume minecraft:milk_bucket"]).await;
    ann.until(|p| p.own.at(36) == some("bucket", 1)).await;

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "flint_and_steel", 1);
    ann.until(|p| p.own.at(36) == some("flint_and_steel", 1))
        .await;
    strike(&mut ann).await;
    hear(&mut ann, &["damage minecraft:flint_and_steel 1 false"]).await;
    ann.until(|p| p.own.at(36) == damaged("flint_and_steel", 1))
        .await;

    at_her_feet(&instance, &mut ann, "bow").await;
    hear(&mut ann, &["pickup minecraft:arrow 1"]).await;
    ann.until(|p| p.own.total(item("arrow")) == 1).await;

    at_her_feet(&instance, &mut ann, "trident").await;
    let lines = [
        "damage minecraft:trident 1 false",
        "pickup minecraft:trident 1",
    ];
    hear(&mut ann, &lines).await;
    ann.until(|p| p.own.at(36) == damaged("trident", 1)).await;

    spared_throws(&instance, &mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_thrown_trident_is_unworn_when_its_damage_is_refused() {
    let (instance, mut ann, _dir) = ann_with("test:items-unworn").await;
    at_her_feet(&instance, &mut ann, "trident").await;
    // Back in the slot only once she has taken it up again.
    ann.until(|p| !p.collected.is_empty() && p.own.at(36) == some("trident", 1))
        .await;
    instance.shutdown().await;
}
