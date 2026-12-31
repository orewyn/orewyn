//! `host:players` cooldowns: a plugin puts an item of a player on cooldown, reads and ends it,
//! the client is told, and a use in that time does nothing (issue 3378).

use orewyn::instance::Instance;
use orewyn::protocol::Identifier;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, DataComponent, UseCooldown,
};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use crate::projectiles::{thing, throw};
use common::building::{
    HOTBAR, handled, item, joined, seen_until_ack, start_plugins, state_of, world,
};
use common::plugins::{self, Dir};
use common::worlds::{no_others_for, others_until, seen_until};

const SNOWBALL: &str = "minecraft:snowball";
/// Towards negative z, a little up: away from everyone.
const NORTH: (f32, f32) = (180.0, -30.0);

/// Ann with `name` in her hand, and Bob who watches, in a flat creative world.
async fn start(name: &str) -> (Dir, Instance, TestClient, TestClient) {
    let dir = plugins::package_of("orewyn_test_vitals");
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    ann.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    handled(&mut ann).await;
    handled(&mut bob).await;
    (dir, instance, ann, bob)
}

/// Runs `/body what` and returns the line that Ann is told and that starts with `starts`.
async fn body(ann: &mut TestClient, what: &str, starts: &str) -> String {
    ann.command(&format!("body {what}")).await.unwrap();
    let line = |got: &[Seen]| {
        got.iter().find_map(|s| match s {
            Seen::Message(m) if m.starts_with(starts) => Some(m.clone()),
            _ => None,
        })
    };
    let got = seen_until(ann, |_, got| line(got).is_some()).await;
    line(&got).unwrap_or_else(|| panic!("no reply to {what}: {got:?}"))
}

/// The ticks that the plugin reads: of the snowball, of `test:dash` and of the ender pearl.
async fn resting(ann: &mut TestClient) -> [u32; 3] {
    let line = body(ann, "resting", "resting ").await;
    let mut left = line.split(' ').skip(1).map(|n| n.parse().unwrap());
    std::array::from_fn(|_| left.next().unwrap())
}

/// A use of Ann's item that Bob sees nothing of.
async fn nothing_thrown(ann: &mut TestClient, bob: &mut TestClient, sequence: i32) {
    throw(ann, NORTH, sequence).await;
    seen_until_ack(ann, sequence).await;
    no_others_for(bob, 300, thing).await;
}

async fn thrown(ann: &mut TestClient, bob: &mut TestClient, sequence: i32) {
    throw(ann, NORTH, sequence).await;
    let new = |got: &[Other]| got.iter().any(thing);
    let got = others_until(bob, new).await;
    assert!(new(&got), "{got:?}");
}

#[tokio::test]
async fn an_item_on_cooldown_is_not_used_until_it_ends() {
    let (_dir, instance, mut ann, mut bob) = start("snowball").await;
    body(&mut ann, "rest", "done rest").await;
    seen_until(&mut ann, |c, _| c.cooldown(SNOWBALL) == Some(200)).await;
    assert_eq!(ann.cooldown(SNOWBALL), Some(200));
    let [left, ..] = resting(&mut ann).await;
    assert!((1..=200).contains(&left), "{left}");
    nothing_thrown(&mut ann, &mut bob, 1).await;

    body(&mut ann, "ready", "done ready").await;
    seen_until(&mut ann, |c, _| c.cooldown(SNOWBALL) == Some(0)).await;
    assert_eq!(resting(&mut ann).await, [0, 0, 0]);
    thrown(&mut ann, &mut bob, 2).await;

    // One that runs out; the group without a namespace is Minecraft's.
    body(&mut ann, "brief", "done brief").await;
    seen_until(&mut ann, |c, _| c.cooldown(SNOWBALL) == Some(10)).await;
    while resting(&mut ann).await[0] > 0 {}
    thrown(&mut ann, &mut bob, 3).await;

    let refused = body(&mut ann, "nogroup", "a cooldown group").await;
    assert!(refused.contains("namespace:path"), "{refused}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_group_of_a_component_holds_only_its_items() {
    let (_dir, instance, mut ann, mut bob) = start("snowball").await;
    let dash = DataComponent::UseCooldown {
        value: UseCooldown {
            seconds: 1.0,
            cooldown_group: Some(Identifier::new("test:dash").unwrap()),
        },
    };
    ann.set_creative_stack(HOTBAR, item("snowball"), 1, vec![dash])
        .await
        .unwrap();
    body(&mut ann, "dash", "done dash").await;
    nothing_thrown(&mut ann, &mut bob, 1).await;
    // A plain snowball is in the group of its item.
    ann.set_creative_slot(HOTBAR, item("snowball"))
        .await
        .unwrap();
    thrown(&mut ann, &mut bob, 2).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_block_on_cooldown_is_not_placed() {
    let (_dir, instance, mut ann, _bob) = start("stone").await;
    let air = state_of("air");
    body(&mut ann, "wall", "done wall").await;
    ann.use_item_on([1, 62, 0], BlockFace::Up, 1).await.unwrap();
    seen_until_ack(&mut ann, 1).await;
    assert_eq!(ann.block_at(1, 63, 0), air);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cooldown_of_the_core_is_one_that_plugins_read() {
    let (_dir, instance, mut ann, _bob) = start("ender_pearl").await;
    throw(&mut ann, NORTH, 1).await;
    seen_until(&mut ann, |c, _| {
        c.cooldown("minecraft:ender_pearl") == Some(20)
    })
    .await;
    assert_eq!(ann.cooldown("minecraft:ender_pearl"), Some(20));
    let [_, _, left] = resting(&mut ann).await;
    assert!(left <= 20, "{left}");
    instance.shutdown().await;
}
