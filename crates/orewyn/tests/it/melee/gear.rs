//! What a fight leaves behind: worn weapons, shields and armour, and the health that a
//! player keeps over a rejoin (issues #578 and #885).

use crate::common::building::handled;
use crate::common::fights::no_fight_for;
use crate::common::scene;
use crate::common::worlds::fought_until;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{Fought, TestClient};

use crate::common::building::world;
use crate::common::inventory::Player;
use crate::common::mobs::removed;
use crate::common::worlds::{join, others_until, seen_until};
use crate::melee::{Duel, duel, duel_on, health, hurt, rest};
use crate::melee_enchanted::equip;

/// Numbers in the enchantment registry.
const SHARPNESS: i32 = 33;
const THORNS: i32 = 39;
const UNBREAKING: i32 = 40;

/// Slots of the player's own window.
const CHEST: i16 = 6;
const HELD: i16 = 36;
const OFF_HAND: i16 = 45;

/// How worn what the player of `client` has in `slot` is, once it shows `wear` or more, and
/// after 600 ms in which it shows no more.
async fn wear_in(client: TestClient, slot: usize, wear: i32) -> Option<i32> {
    let mut player = Player::new(client);
    let shown = |p: &Player| p.own.at(slot).map(|s| s.damage);
    player.until(|p| shown(p).is_some_and(|d| d >= wear)).await;
    player
        .stays(600, |p| shown(p).is_some_and(|d| d <= wear))
        .await;
    shown(&player)
}

/// Ann hits Bob once. How worn what Bob has in `slot` is then, expecting `wear`.
async fn wear_of_bob(d: Duel, slot: usize, wear: i32) -> Option<i32> {
    let Duel {
        instance,
        mut ann,
        bob,
        bob_seen,
        ..
    } = d;
    ann.attack(bob_seen).await.unwrap();
    let got = wear_in(bob, slot, wear).await;
    instance.shutdown().await;
    got
}

/// Ann hits Bob twice at once, the second time while Bob cannot be hurt. How worn what Ann
/// holds is then, expecting `wear`.
async fn wear_of_ann(d: Duel, wear: i32) -> Option<i32> {
    let Duel {
        instance,
        mut ann,
        bob_seen,
        ..
    } = d;
    ann.attack(bob_seen).await.unwrap();
    ann.attack(bob_seen).await.unwrap();
    let got = wear_in(ann, 36, wear).await;
    instance.shutdown().await;
    got
}

#[tokio::test]
async fn a_hit_that_counts_wears_the_weapon_once() {
    for (weapon, wear) in [
        ("diamond_sword", 1),
        ("iron_axe", 2),
        ("iron_pickaxe", 2),
        ("trident", 1),
    ] {
        let mut d = duel("").await;
        equip(&mut d, "Ann", HELD, weapon, SHARPNESS, 0).await;
        rest(&mut d, 30).await;
        assert_eq!(Box::pin(wear_of_ann(d, wear)).await, Some(wear), "{weapon}");
    }
}

#[tokio::test]
async fn a_stab_that_hits_wears_the_spear() {
    let mut d = duel("").await;
    d.bob.move_to(3.5, 64.0, 0.5).await.unwrap();
    handled(&mut d.bob).await;
    equip(&mut d, "Ann", HELD, "diamond_spear", SHARPNESS, 0).await;
    d.ann.look(-90.0, 0.0).await.unwrap();
    // A spear is ready again after some seconds.
    rest(&mut d, 70).await;
    d.ann
        .dig(PlayerActionKind::Stab, [0, 0, 0], BlockFace::Down, 0)
        .await
        .unwrap();
    let wear = wear_in(d.ann, 36, 1).await;
    d.instance.shutdown().await;
    assert_eq!(wear, Some(1));
}

#[tokio::test]
async fn unbreaking_spares_the_weapon() {
    let mut d = duel("").await;
    // At this level a point of wear is taken once in 256 times.
    equip(&mut d, "Ann", HELD, "iron_axe", UNBREAKING, 255).await;
    rest(&mut d, 30).await;
    let Duel {
        instance,
        mut ann,
        mut bob,
        bob_seen,
        ..
    } = d;
    ann.attack(bob_seen).await.unwrap();
    ann.attack(bob_seen).await.unwrap();
    hurt(&mut bob).await;
    let mut ann = Player::new(ann);
    ann.stays(600, |p| p.own.at(36).is_none_or(|s| s.damage < 2))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_decides_whether_the_weapon_wears() {
    for (plugin, wear) in [("test:items-stop", 0), ("test:items-see", 1)] {
        let mut d = duel(plugin).await;
        equip(&mut d, "Ann", HELD, "diamond_sword", SHARPNESS, 0).await;
        rest(&mut d, 30).await;
        assert_eq!(Box::pin(wear_of_ann(d, wear)).await, Some(wear), "{plugin}");
    }
}

#[tokio::test]
async fn a_blocked_hit_costs_the_shield_durability() {
    let mut d = duel("").await;
    equip(&mut d, "Ann", HELD, "diamond_sword", SHARPNESS, 0).await;
    equip(&mut d, "Bob", OFF_HAND, "shield", SHARPNESS, 0).await;
    // Towards Ann.
    d.bob.look(90.0, 0.0).await.unwrap();
    d.bob
        .use_item(InteractionHand::OffHand, (90.0, 0.0), 1)
        .await
        .unwrap();
    handled(&mut d.bob).await;
    // A shield blocks some ticks after it is raised.
    rest(&mut d, 12).await;
    // One, and the 7 that it stopped.
    assert_eq!(wear_of_bob(d, 45, 8).await, Some(8));
}

/// A use that follows the switch in the same tick stays, as vanilla does (issue #3979).
#[tokio::test]
async fn a_shield_raised_right_after_switching_to_it_blocks() {
    let mut d = duel("").await;
    equip(&mut d, "Ann", HELD, "diamond_sword", SHARPNESS, 0).await;
    equip(&mut d, "Bob", HELD + 1, "shield", SHARPNESS, 0).await;
    d.bob.look(90.0, 0.0).await.unwrap();
    d.bob.select_slot(1).await.unwrap();
    d.bob
        .use_item(InteractionHand::MainHand, (90.0, 0.0), 1)
        .await
        .unwrap();
    handled(&mut d.bob).await;
    rest(&mut d, 12).await;
    assert_eq!(wear_of_bob(d, 37, 8).await, Some(8));
}

/// As vanilla: the client draws it, and the shield cannot be raised until it ends.
#[tokio::test]
async fn an_axe_puts_the_shield_on_cooldown() {
    let mut d = duel("").await;
    equip(&mut d, "Ann", HELD, "iron_axe", SHARPNESS, 0).await;
    equip(&mut d, "Bob", OFF_HAND, "shield", SHARPNESS, 0).await;
    d.bob.look(90.0, 0.0).await.unwrap();
    d.bob
        .use_item(InteractionHand::OffHand, (90.0, 0.0), 1)
        .await
        .unwrap();
    handled(&mut d.bob).await;
    rest(&mut d, 22).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let cooling = |c: &TestClient| c.cooldown("minecraft:shield");
    seen_until(&mut d.bob, |c, _| cooling(c).is_some()).await;
    assert_eq!(cooling(&d.bob), Some(100));
}

#[tokio::test]
async fn a_hit_wears_the_armour_by_a_quarter_of_it() {
    let mut d = duel("").await;
    equip(&mut d, "Ann", HELD, "diamond_sword", SHARPNESS, 5).await;
    equip(&mut d, "Bob", CHEST, "iron_chestplate", SHARPNESS, 0).await;
    rest(&mut d, 14).await;
    // A quarter of 10, rounded down.
    assert_eq!(wear_of_bob(d, 6, 2).await, Some(2));
}

#[tokio::test]
async fn thorns_costs_the_piece_that_hurts_back() {
    let mut d = duel("").await;
    // A level that returns every hit, on a piece that is no armour.
    equip(&mut d, "Bob", CHEST, "elytra", THORNS, 10).await;
    assert_eq!(wear_of_bob(d, 6, 2).await, Some(2));
}

#[tokio::test]
async fn a_player_comes_back_with_the_health_it_left_with() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = scene::start(&world("survival", 0.5, Some(&path)), "stone").await;
    let mut d = duel_on(instance, 63.0).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let got = hurt(&mut d.bob).await;
    no_fight_for(&mut d.bob, 600, |f| matches!(f, Fought::Health(_))).await;
    assert_eq!(health(&got), [19.0]);
    let Duel {
        instance,
        mut ann,
        bob,
        bob_seen,
        ..
    } = d;
    drop(bob);
    others_until(&mut ann, |got| removed(got, bob_seen)).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let got = fought_until(&mut bob, |got| health(got).last() == Some(&19.0)).await;
    let other = |f: &Fought| matches!(f, Fought::Health(h) if (h - 19.0).abs() > f32::EPSILON);
    no_fight_for(&mut bob, 600, other).await;
    assert_eq!(health(&got).last(), Some(&19.0), "{got:?}");
    instance.shutdown().await;
}
