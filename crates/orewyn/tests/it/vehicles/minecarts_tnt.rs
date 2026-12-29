//! What sets a TNT minecart off, as a client sees it (issue #722).

use crate::common::clock::hurry;
use orewyn::instance::Instance;
use orewyn::tools::testclient::Other;

use super::minecarts_damage::{cart, shot_cart};
use crate::common::building::{joined, start, world};
use crate::minecarts::{others, removed, set_down, spawned};

/// The number of the enchantment Flame, and the event that lights a TNT cart.
const FLAME: i32 = 12;
const LIT: i8 = 70;

fn lit(got: &[Other], cart: i32) -> bool {
    got.contains(&Other::Signalled(cart, LIT))
}

fn radius(got: &[Other]) -> Option<f32> {
    got.iter().find_map(|o| match o {
        Other::Exploded { radius, .. } => Some(*radius),
        _ => None,
    })
}

/// Puts a powered activator rail under the cart that `set_down` placed.
fn activate(instance: &Instance) {
    instance.command("setblock 2 62 2 redstone_block");
    instance.command("setblock 2 63 2 activator_rail[shape=east_west]");
}

#[tokio::test]
async fn a_powered_activator_rail_lights_it_and_its_explosion_leaves_the_rail() {
    hurry();
    let (instance, mut ann, id) = cart("tnt_minecart").await;
    activate(&instance);
    let got = others(&mut ann, 2000).await;
    assert!(lit(&got, id) && radius(&got).is_none(), "{got:?}");
    let rail = ann.block_at(2, 63, 2);
    // The fuse burns for four seconds.
    let got = others(&mut ann, 4000).await;
    assert!(radius(&got).is_some_and(|r| r >= 4.0), "{got:?}");
    assert!(removed(&got, id), "{got:?}");
    assert_eq!(ann.block_at(2, 63, 2), rail);
    assert_ne!(rail, Some(0));
    instance.shutdown().await;
}

#[tokio::test]
async fn lava_lights_it_with_a_short_fuse() {
    hurry();
    let (instance, mut ann, id) = cart("tnt_minecart").await;
    instance.command("setblock 2 63 2 lava");
    let got = others(&mut ann, 3000).await;
    assert!(lit(&got, id) && radius(&got).is_some(), "{got:?}");
    assert!(removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn it_stays_where_tnt_may_not_explode() {
    hurry();
    let (instance, mut ann, id) = cart("tnt_minecart").await;
    instance.command("gamerule tnt_explodes false");
    activate(&instance);
    let got = others(&mut ann, 5000).await;
    assert!(!lit(&got, id) && radius(&got).is_none(), "{got:?}");
    assert!(!removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lit_cart_burns_on_after_a_restart() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let id = set_down(&mut ann, "tnt_minecart").await;
    activate(&instance);
    let got = others(&mut ann, 500).await;
    assert!(lit(&got, id), "{got:?}");
    // Nothing lights it again after the restart.
    instance.command("setblock 2 63 2 rail[shape=east_west]");
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    let got = others(&mut ann, 6000).await;
    assert!(radius(&got).is_some(), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_burning_arrow_sets_it_off_at_once() {
    hurry();
    let (instance, id, got) = shot_cart("tnt_minecart", (FLAME, 1)).await;
    // The speed of the arrow adds to the power.
    assert!(radius(&got).is_some_and(|r| r > 4.0), "{got:?}");
    assert!(removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hit_takes_an_unlit_cart_as_any_other() {
    hurry();
    let (instance, mut ann, id) = cart("tnt_minecart").await;
    ann.attack(id).await.unwrap();
    let got = others(&mut ann, 1500).await;
    assert!(removed(&got, id) && spawned(&got).is_empty(), "{got:?}");
    assert!(radius(&got).is_none(), "{got:?}");
    instance.shutdown().await;
}
