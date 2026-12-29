//! Frames and paintings break when what holds them goes, when a shot meets them and when an
//! explosion reaches them, with `entity_drops` on and off (issue #2869).

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{DataComponent, EntityDataValue, ItemStack};
use orewyn::protocol::{Nbt, TextComponent};
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::building::{item, joined, start, world};
use crate::common::clock::hurry;
use crate::common::inventory::Player;
use crate::common::mobs::{dropped, removed, spawned};
use crate::common::worlds::{others_until, until};
use crate::hanging_drops::hang;

/// Towards the frame and towards the painting beside it, from the spawn point.
const AT_THE_FRAME: (f32, f32) = (0.0, 37.0);
const AT_THE_PAINTING: (f32, f32) = (-34.0, 31.0);

struct Scene {
    instance: Instance,
    ann: Player,
    bob: Player,
    frame: i32,
    painting: i32,
}

/// A frame with a diamond and a painting, each on its own stone block.
async fn scene(drops: bool) -> Scene {
    hurry();
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut bob = Player::new(joined(&instance, "Bob").await);
    let frame = hang(&instance, (&mut ann, &mut bob), ("item_frame", [0, 63, 2])).await;
    instance.command("give Ann diamond");
    ann.until(|a| a.own.total(item("diamond")) == 1).await;
    ann.client
        .use_entity(frame, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|a| a.own.total(item("diamond")) == 0).await;
    let painting = hang(&instance, (&mut ann, &mut bob), ("painting", [1, 63, 2])).await;
    instance.command(&format!("gamerule entity_drops {drops}"));
    // Bob watches from where nothing is in the way of a shot.
    instance.command("tp Bob 0.5 63 -5.5");
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let there = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Teleport { .. }));
    let got = until(&mut bob.client, read, there).await;
    assert!(there(&got), "{got:?}");
    Scene {
        instance,
        ann,
        bob,
        frame,
        painting,
    }
}

/// What Bob sees until `done` holds, and what was on its way by then: a cow that is summoned
/// after it comes last.
async fn watch(s: &mut Scene, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
    let mut got = others_until(&mut s.bob.client, &done).await;
    assert!(done(&got), "{got:?}");
    s.instance.command("summon cow -8 63 -8 {NoAI:1b}");
    let after = others_until(&mut s.bob.client, |got| spawned(got, "cow") > 0).await;
    got.extend(after);
    got
}

/// That what was dropped is each of `items`, or nothing with `entity_drops` off.
fn assert_dropped(got: &[Other], drops: bool, items: &[&str]) {
    let mut found = dropped(got);
    let mut wanted: Vec<i32> = items.iter().filter(|_| drops).map(|n| item(n)).collect();
    found.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(found, wanted, "{got:?}");
}

async fn support_goes(drops: bool) {
    let mut s = scene(drops).await;
    // The block behind the frame goes, and a block takes the place of the painting.
    s.instance.command("setblock 0 63 2 air");
    s.instance.command("setblock 1 63 1 stone");
    let gone = [s.frame, s.painting];
    let got = watch(&mut s, |got| gone.iter().all(|&id| removed(got, id))).await;
    assert_dropped(&got, drops, &["item_frame", "diamond", "painting"]);
    s.instance.shutdown().await;
}

async fn a_snowball_meets(drops: bool) {
    let mut s = scene(drops).await;
    s.instance.command("give Ann snowball 3");
    s.ann.until(|a| a.own.total(item("snowball")) == 3).await;
    let (frame, painting) = (s.frame, s.painting);
    // The first knocks the diamond out of the frame, and the second breaks it.
    throw(&mut s, AT_THE_FRAME, 10).await;
    let got = watch(&mut s, |got| described(got, frame)).await;
    assert!(!removed(&got, frame), "{got:?}");
    assert_dropped(&got, drops, &["diamond"]);
    throw(&mut s, AT_THE_FRAME, 11).await;
    let got = watch(&mut s, |got| removed(got, frame)).await;
    assert_dropped(&got, drops, &["item_frame"]);
    throw(&mut s, AT_THE_PAINTING, 12).await;
    let got = watch(&mut s, |got| removed(got, painting)).await;
    assert_dropped(&got, drops, &["painting"]);
    s.instance.shutdown().await;
}

async fn throw(s: &mut Scene, look: (f32, f32), sequence: i32) {
    let hand = InteractionHand::MainHand;
    s.ann.client.use_item(hand, look, sequence).await.unwrap();
}

/// Whether the client was told something new about the entity `id`.
fn described(got: &[Other], id: i32) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Described { id: of, .. } if *of == id))
}

async fn an_explosion_reaches(drops: bool) {
    let mut s = scene(drops).await;
    s.instance.command("tp Ann 0.5 63 -9.5");
    s.instance.command("setblock 3 63 0 tnt");
    s.instance.command("setblock 3 63 -1 redstone_block");
    let gone = [s.frame, s.painting];
    let got = watch(&mut s, |got| gone.iter().all(|&id| removed(got, id))).await;
    // The blocks that it breaks drop too, so only these are looked for.
    let found = dropped(&got);
    for name in ["item_frame", "diamond", "painting"] {
        assert_eq!(found.contains(&item(name)), drops, "{name}: {got:?}");
    }
    s.instance.shutdown().await;
}

#[tokio::test]
async fn what_loses_its_support_drops() {
    support_goes(true).await;
}

#[tokio::test]
async fn what_loses_its_support_without_entity_drops_leaves_nothing() {
    support_goes(false).await;
}

#[tokio::test]
async fn a_snowball_empties_a_frame_and_breaks_what_hangs() {
    a_snowball_meets(true).await;
}

#[tokio::test]
async fn a_snowball_without_entity_drops_leaves_nothing() {
    a_snowball_meets(false).await;
}

#[tokio::test]
async fn an_explosion_breaks_what_hangs() {
    an_explosion_reaches(true).await;
}

#[tokio::test]
async fn an_explosion_without_entity_drops_leaves_nothing() {
    an_explosion_reaches(false).await;
}

#[tokio::test]
async fn a_named_frame_drops_under_its_name() {
    hurry();
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 0 63 2 stone");
    instance.command("give Ann item_frame[custom_name=\"Post\"]");
    ann.until(|a| a.own.total(item("item_frame")) == 1).await;
    ann.client
        .use_item_on([0, 63, 2], BlockFace::North, 1)
        .await
        .unwrap();
    others_until(&mut ann.client, |got| spawned(got, "item_frame") > 0).await;
    instance.command("setblock 0 63 2 air");
    let post = TextComponent::from_nbt(Nbt::String("Post".into())).unwrap();
    let name = DataComponent::CustomName { value: post };
    others_until(&mut ann.client, |got| {
        got.iter().any(|o| {
            matches!(o, Other::Described { values, .. } if values.iter().any(|(_, v)| matches!(v,
                EntityDataValue::ItemStack { value: ItemStack::Stack { components, .. } }
                    if components.changes.added.contains(&name))))
        })
    })
    .await;
    instance.shutdown().await;
}
