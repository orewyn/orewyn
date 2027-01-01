//! What breaks, pushes and lights minecarts, as a client sees it (issues #786 and #819).

use crate::common::clock::hurry;
use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Dropped, Other, Seen, TestClient};

use crate::bows::shoot;
use crate::common::building::{HOTBAR, item, joined, world};
use crate::common::mobs::dropped;
use crate::common::worlds::{no_others_for, nothing_for, others_until};
use crate::enchanted_tools::{ann, equip};
use crate::minecarts::{others, removed, set_down, spawned};

/// The event that lights a TNT cart.
const LIT: i8 = 70;

/// Ann in creative with a cart of `kind` on a rail at 2 63 2.
pub(super) async fn cart(kind: &str) -> (Instance, TestClient, i32) {
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let id = set_down(&mut ann, kind).await;
    (instance, ann, id)
}

/// Sets off a block of TNT at `x y z` and returns what Ann sees until `done` holds.
async fn explode_at(
    instance: &Instance,
    ann: &mut TestClient,
    [x, y, z]: [i32; 3],
    done: impl Fn(&[Other]) -> bool,
) -> Vec<Other> {
    instance.command(&format!("setblock {x} {y} {z} tnt"));
    instance.command(&format!("setblock {x} {y} {} redstone_block", z + 1));
    others_until(ann, done).await
}

/// Whether the cart moved north along its rail.
fn pushed(got: &[Other], cart: i32) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Moved { id, position, .. } if *id == cart && position.2 < 2.45))
}

fn explosions(got: &[Other]) -> usize {
    let boom = |o: &&Other| matches!(o, Other::Exploded { .. });
    got.iter().filter(boom).count()
}

#[tokio::test]
async fn an_explosion_breaks_a_cart() {
    hurry();
    let (instance, mut ann, id) = cart("minecart").await;
    let got = explode_at(&instance, &mut ann, [4, 63, 2], |got| removed(got, id)).await;
    assert!(removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_far_explosion_pushes_a_cart() {
    hurry();
    let (instance, mut ann, id) = cart("minecart").await;
    // Seven blocks east and three south: near enough to push it north along its rail, too far
    // to break it, wherever the primed TNT hops to.
    let done = |got: &[Other]| explosions(got) > 0 && pushed(got, id);
    let got = explode_at(&instance, &mut ann, [9, 63, 5], done).await;
    assert_eq!(explosions(&got), 1, "{got:?}");
    assert!(!removed(&got, id), "{got:?}");
    assert!(pushed(&got, id), "{got:?}");
    no_others_for(&mut ann, 500, |o| {
        matches!(o, Other::Exploded { .. }) || removed(std::slice::from_ref(o), id)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wind_burst_pushes_a_cart_and_does_not_break_it() {
    let (instance, mut ann, id) = cart("minecart").await;
    let charge = item("wind_charge");
    ann.set_creative_slot(HOTBAR, charge).await.unwrap();
    // Ann stands south of the cart and throws at her feet, so the burst pushes it north.
    ann.move_to(2.5, 63.0, 4.0).await.unwrap();
    others(&mut ann, 600).await;
    let down = (0.0, 90.0);
    ann.use_item(InteractionHand::MainHand, down, 3)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| pushed(got, id)).await;
    assert!(!removed(&got, id), "{got:?}");
    assert!(pushed(&got, id), "{got:?}");
    no_others_for(&mut ann, 500, |o| removed(std::slice::from_ref(o), id)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_explosion_lights_a_tnt_cart() {
    hurry();
    let (instance, mut ann, id) = cart("tnt_minecart").await;
    let done = |got: &[Other]| explosions(got) >= 2 && removed(got, id);
    let got = explode_at(&instance, &mut ann, [4, 63, 2], done).await;
    assert!(got.contains(&Other::Signalled(id, LIT)), "{got:?}");
    assert_eq!(explosions(&got), 2, "{got:?}");
    assert!(removed(&got, id), "{got:?}");
    no_others_for(&mut ann, 500, |o| matches!(o, Other::Exploded { .. })).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn fire_breaks_a_cart_into_its_item() {
    let (instance, mut ann, id) = cart("minecart").await;
    instance.command("setblock 2 63 2 fire");
    let done = |got: &[Other]| removed(got, id) && !spawned(got).is_empty();
    let got = others_until(&mut ann, done).await;
    assert!(removed(&got, id), "{got:?}");
    assert_eq!(spawned(&got).len(), 1, "{got:?}");
    no_others_for(&mut ann, 500, |o| matches!(o, Other::Spawned { .. })).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn lava_breaks_a_cart() {
    let (instance, mut ann, id) = cart("minecart").await;
    // The item burns up in the lava at once.
    instance.command("setblock 2 63 2 lava");
    let got = others_until(&mut ann, |got| removed(got, id)).await;
    assert!(removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

/// Bob sets a cart of `kind` on a rail and Ann shoots it with a bow of `enchantment` and
/// level. Returns what Bob sees until `done` holds for it and the cart.
pub(super) async fn shot_cart(
    kind: &str,
    enchantment: (i32, i32),
    done: impl Fn(&[Other], i32) -> bool,
) -> (Instance, i32, Vec<Other>) {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("gamemode creative Bob");
    bob.move_to(2.5, 63.0, 0.5).await.unwrap();
    let id = set_down(&mut bob, kind).await;
    let mut ann = ann(&instance).await;
    // Ann stands six blocks west of the cart and looks at it.
    ann.client.move_to(-3.5, 63.0, 2.5).await.unwrap();
    equip(&instance, &mut ann, 36, "bow", enchantment, 0).await;
    instance.command("gamemode survival Ann");
    instance.command("give Ann arrow 1");
    ann.wait(600).await;
    others(&mut bob, 300).await;
    shoot(&mut ann.client, (-90.0, 9.0), 1300).await;
    let got = others_until(&mut bob, |got| done(got, id)).await;
    (instance, id, got)
}

#[tokio::test]
async fn an_arrow_breaks_a_cart() {
    let (instance, id, got) = shot_cart("minecart", (0, 0), removed).await;
    assert!(removed(&got, id), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_broken_command_block_cart_leaves_a_plain_minecart() {
    hurry();
    let (instance, mut ann, id) = cart("command_block_minecart").await;
    instance.command("setblock 4 63 2 tnt");
    instance.command("setblock 4 63 3 redstone_block");
    let plain = item("minecart");
    let got = others_until(&mut ann, |got| dropped(got).contains(&plain)).await;
    assert!(removed(&got, id), "{got:?}");
    let got = dropped(&got);
    assert!(got.contains(&item("minecart")), "{got:?}");
    assert!(!got.contains(&item("command_block_minecart")), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_entity_drops_rule_decides_whether_a_broken_cart_leaves_its_item() {
    hurry();
    for drops in [false, true] {
        let (instance, mut ann, id) = cart("minecart").await;
        instance.command(&format!("gamerule entity_drops {drops}"));
        let cart = item("minecart");
        let done = |got: &[Other]| removed(got, id) && (!drops || dropped(got).contains(&cart));
        let got = explode_at(&instance, &mut ann, [4, 63, 2], done).await;
        assert!(removed(&got, id), "{got:?}");
        assert_eq!(dropped(&got).contains(&cart), drops, "{got:?}");
        nothing_for(&mut ann, 500, |s| {
            !drops && matches!(s, Seen::Dropped(Dropped::Item(_, stack)) if stack.item == cart)
        })
        .await;
        instance.shutdown().await;
    }
}
