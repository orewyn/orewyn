//! What sets a TNT minecart off, as a client sees it (issue #722).

use crate::common::clock::hurry;
use orewyn::instance::Instance;
use orewyn::tools::testclient::Other;

use super::minecarts_damage::{cart, shot_cart};
use crate::common::building::{joined, passes, world};
use crate::common::scene::start;
use crate::common::worlds::{no_others_for, others_until, stays, watch};
use crate::minecarts::{removed, set_down, spawned};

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
    let (instance, mut ann, id) = cart("tnt_minecart").await;
    activate(&instance);
    let got = others_until(&mut ann, |got| lit(got, id)).await;
    assert!(lit(&got, id) && radius(&got).is_none(), "{got:?}");
    let rail = ann.block_at(2, 63, 2);
    // The fuse burns for four seconds.
    let done = |got: &[Other]| radius(got).is_some() && removed(got, id);
    let got = others_until(&mut ann, done).await;
    assert!(radius(&got).is_some_and(|r| r >= 4.0), "{got:?}");
    assert!(removed(&got, id), "{got:?}");
    stays(&mut ann, 500, |c| c.block_at(2, 63, 2) == rail).await;
    assert_ne!(rail, Some(0));
    instance.shutdown().await;
}

#[tokio::test]
async fn lava_lights_it_with_a_short_fuse() {
    let (instance, mut ann, id) = cart("tnt_minecart").await;
    instance.command("setblock 2 63 2 lava");
    let done = |got: &[Other]| lit(got, id) && radius(got).is_some() && removed(got, id);
    let got = others_until(&mut ann, done).await;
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
    let went_off = |got: &[Other]| lit(got, id) || radius(got).is_some() || removed(got, id);
    // Not `passes` first, which would drop what the cart does meanwhile.
    let got = watch(&instance, &mut ann, |_| true).await;
    assert!(!went_off(&got), "{got:?}");
    let powered = "activator_rail[powered=true,shape=east_west]";
    passes(&mut ann, [2, 63, 2], powered).await;
    no_others_for(&mut ann, 5000, |o| went_off(std::slice::from_ref(o))).await;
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
    let got = others_until(&mut ann, |got| lit(got, id)).await;
    assert!(lit(&got, id), "{got:?}");
    // Nothing lights it again after the restart.
    instance.command("setblock 2 63 2 rail[shape=east_west]");
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    let got = others_until(&mut ann, |got| radius(got).is_some()).await;
    assert!(radius(&got).is_some(), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_burning_arrow_sets_it_off_at_once() {
    let (instance, id, got) = shot_cart("tnt_minecart", (FLAME, 1), |got, cart| {
        radius(got).is_some() && removed(got, cart)
    })
    .await;
    // The speed of the arrow adds to the power.
    assert!(radius(&got).is_some_and(|r| r > 4.0), "{got:?}");
    assert!(removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hit_takes_an_unlit_cart_as_any_other() {
    let (instance, mut ann, id) = cart("tnt_minecart").await;
    ann.attack(id).await.unwrap();
    let got = others_until(&mut ann, |got| removed(got, id)).await;
    assert!(removed(&got, id) && spawned(&got).is_empty(), "{got:?}");
    assert!(radius(&got).is_none(), "{got:?}");
    no_others_for(&mut ann, 500, |o| {
        matches!(o, Other::Spawned { .. } | Other::Exploded { .. })
    })
    .await;
    instance.shutdown().await;
}
