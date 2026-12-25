//! What sets a TNT minecart off, as a client sees it (issue #722).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::bows::shoot;
use crate::common::building::{joined, start, world};
use crate::enchanted_tools::{ann, equip};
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

/// Ann in `game_mode` with a TNT cart on a rail.
async fn cart(game_mode: &str) -> (Instance, TestClient, i32) {
    let instance = start(&world(game_mode, 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let id = set_down(&mut ann, "tnt_minecart").await;
    (instance, ann, id)
}

#[tokio::test]
async fn a_powered_activator_rail_lights_it_and_its_explosion_leaves_the_rail() {
    let (instance, mut ann, id) = cart("creative").await;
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
    let (instance, mut ann, id) = cart("creative").await;
    instance.command("setblock 2 63 2 lava");
    let got = others(&mut ann, 3000).await;
    assert!(lit(&got, id) && radius(&got).is_some(), "{got:?}");
    assert!(removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn it_stays_where_tnt_may_not_explode() {
    let (instance, mut ann, id) = cart("creative").await;
    instance.command("gamerule tnt_explodes false");
    activate(&instance);
    let got = others(&mut ann, 5000).await;
    assert!(!lit(&got, id) && radius(&got).is_none(), "{got:?}");
    assert!(!removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lit_cart_burns_on_after_a_restart() {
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
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("gamemode creative Bob");
    bob.move_to(2.5, 63.0, 0.5).await.unwrap();
    let id = set_down(&mut bob, "tnt_minecart").await;
    let mut ann = ann(&instance).await;
    // Ann stands six blocks west of the cart and looks at it.
    ann.client.move_to(-3.5, 63.0, 2.5).await.unwrap();
    equip(&instance, &mut ann, 36, "bow", (FLAME, 1), 0).await;
    instance.command("gamemode survival Ann");
    instance.command("give Ann arrow 1");
    ann.wait(600).await;
    others(&mut bob, 300).await;
    shoot(&mut ann.client, (-90.0, 9.0), 1300).await;
    let got = others(&mut bob, 1500).await;
    // The speed of the arrow adds to the power.
    assert!(radius(&got).is_some_and(|r| r > 4.0), "{got:?}");
    assert!(removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hit_takes_an_unlit_cart_as_any_other() {
    let (instance, mut ann, id) = cart("creative").await;
    ann.attack(id).await.unwrap();
    let got = others(&mut ann, 1500).await;
    assert!(removed(&got, id) && spawned(&got).is_empty(), "{got:?}");
    assert!(radius(&got).is_none(), "{got:?}");
    instance.shutdown().await;
}
