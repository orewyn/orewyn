//! The mounts of a plugin's mobs (`test:herd`): a client saddles one, gets on, moves it as
//! fast as the plugin said, is put back when it is faster, and is thrown off when the plugin
//! says so.

mod advancements;
mod camel;
mod dismount;
mod falls;
mod footing;
mod hover;
mod outfit;
mod taming;

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetCreativeModeSlot;
use orewyn::tools::testclient::protocol::generated::types::{InteractionHand, UntrustedItemStack};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{HOTBAR, item, joined};
use crate::common::plugins;
use crate::common::worlds::{entity_kind, join, no_others_for, others_until};

/// Where the mounts are spawned: far enough that no player pushes them.
const START: (f64, f64, f64) = (3.5, 63.0, 0.5);

async fn world() -> (Instance, TestClient) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    // `fill` is refused while a chunk of its box is not loaded, and it is asked for only once.
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// Spawns a mob of `kind` beside the players, and gives its entity ID.
pub(crate) async fn summon(instance: &Instance, ann: &mut TestClient, kind: &str) -> i32 {
    let (x, y, z) = START;
    scene::summon(instance, kind, [x, y, z], "{}");
    let kind = entity_kind(kind);
    let spawned = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
    };
    spawned(&others_until(ann, |got| spawned(got).is_some()).await).unwrap()
}

pub(crate) async fn hold(client: &mut TestClient, name: &str) {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
}

pub(crate) async fn empty_hand(client: &mut TestClient) {
    client
        .send_packet(&SetCreativeModeSlot {
            slot: HOTBAR,
            item: UntrustedItemStack::Empty,
        })
        .await
        .unwrap();
}

/// Reads until `done` holds, and fails when it never does.
pub(crate) async fn until_seen(client: &mut TestClient, done: impl Fn(&[Other]) -> bool) {
    let got = others_until(client, &done).await;
    assert!(done(&got), "{got:?}");
}

pub(crate) async fn click(client: &mut TestClient, mob: i32) {
    client
        .use_entity(mob, InteractionHand::MainHand)
        .await
        .unwrap();
}

/// Reads until `mount` carries `count` riders.
pub(crate) async fn riders(client: &mut TestClient, mount: i32, count: usize) {
    until_seen(client, |got| {
        got.iter().any(|o| {
            matches!(o, Other::Passengers { vehicle, riders } if *vehicle == mount && riders.len() == count)
        })
    })
    .await;
}

/// Saddles the mob with `saddle` and gets on it with an empty hand.
pub(crate) async fn saddle_and_mount(ann: &mut TestClient, mob: i32, saddle: &str) {
    hold(ann, saddle).await;
    click(ann, mob).await;
    // The mount shows the saddle before the hand is emptied.
    until_seen(ann, |got| {
        got.iter()
            .any(|o| matches!(o, Other::Equipped { id, .. } if *id == mob))
    })
    .await;
    empty_hand(ann).await;
    click(ann, mob).await;
    riders(ann, mob, 1).await;
}

pub(crate) fn moved(got: &[Other], mount: i32) -> Option<(f64, f64, f64)> {
    got.iter().rev().find_map(|o| match o {
        Other::Moved { id, position, .. } if *id == mount => Some(*position),
        _ => None,
    })
}

/// Waits until the watcher sees the mount at `to`.
pub(crate) async fn seen_at(watcher: &mut TestClient, mount: i32, to: (f64, f64, f64)) {
    until_seen(watcher, |got| {
        moved(got, mount).is_some_and(|at| (at.0 - to.0).abs() < 0.01 && (at.1 - to.1).abs() < 0.01)
    })
    .await;
}

/// Waits until the watcher, who just joined, sees the mount.
pub(crate) async fn appears(watcher: &mut TestClient, mount: i32) {
    until_seen(watcher, |got| {
        got.iter()
            .any(|o| matches!(o, Other::Spawned { id, .. } if *id == mount))
    })
    .await;
}

/// Says that the mount is at `to`, and waits until the instance puts the client back.
pub(crate) async fn refused(ann: &mut TestClient, to: (f64, f64, f64)) -> (f64, f64, f64) {
    ann.move_vehicle(to, -90.0).await.unwrap();
    let back = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::VehicleMoved(at) => Some(*at),
            _ => None,
        })
    };
    back(&others_until(ann, |got| back(got).is_some()).await).unwrap()
}

#[tokio::test]
async fn a_saddled_horse_carries_two_keeps_its_speed_and_bucks() {
    let (instance, mut ann) = world().await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let horse = summon(&instance, &mut ann, "horse").await;
    empty_hand(&mut ann).await;
    click(&mut ann, horse).await;
    let ridden = |o: &Other| matches!(o, Other::Passengers { riders, .. } if !riders.is_empty());
    no_others_for(&mut ann, 500, ridden).await;
    saddle_and_mount(&mut ann, horse, "saddle").await;
    click(&mut bob, horse).await;
    riders(&mut bob, horse, 2).await;

    let step = (START.0 + 0.4, START.1, START.2);
    ann.move_vehicle(step, -90.0).await.unwrap();
    seen_at(&mut bob, horse, step).await;

    let back = refused(&mut ann, (START.0 + 8.0, START.1, START.2)).await;
    assert!((back.0 - step.0).abs() < 0.01, "{back:?}");

    // It does not fly. The client answers from where it was put first.
    ann.move_vehicle(back, -90.0).await.unwrap();
    let back = refused(&mut ann, (back.0, back.1 + 5.0, back.2)).await;
    assert!((back.1 - START.1).abs() < 0.01, "{back:?}");

    // The plugin throws off the rider who holds a stick.
    hold(&mut ann, "stick").await;
    riders(&mut ann, horse, 0).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_strider_goes_where_its_rider_holds_the_fungus_also_over_lava() {
    let (instance, mut ann) = world().await;
    scene::fill(&instance, [4, 62, -1], [8, 62, 1], "lava");
    let strider = summon(&instance, &mut ann, "strider").await;
    saddle_and_mount(&mut ann, strider, "saddle").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    appears(&mut bob, strider).await;

    // Without the fungus the rider does not steer, so the move counts for nothing.
    let over = (START.0 + 1.0, START.1, START.2);
    ann.move_vehicle(over, -90.0).await.unwrap();
    let went = |o: &Other| {
        let to = moved(std::slice::from_ref(o), strider);
        to.is_some_and(|at| (at.0 - over.0).abs() <= 0.5)
    };
    no_others_for(&mut bob, 500, went).await;

    hold(&mut ann, "warped_fungus_on_a_stick").await;
    ann.move_vehicle(over, -90.0).await.unwrap();
    seen_at(&mut bob, strider, over).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_happy_ghast_flies() {
    let (instance, mut ann) = world().await;
    let ghast = summon(&instance, &mut ann, "happy_ghast").await;
    saddle_and_mount(&mut ann, ghast, "green_harness").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    appears(&mut bob, ghast).await;
    let mut at = START;
    for _ in 0..5 {
        at.1 += 1.0;
        ann.move_vehicle(at, -90.0).await.unwrap();
        seen_at(&mut bob, ghast, at).await;
    }
    instance.shutdown().await;
}
