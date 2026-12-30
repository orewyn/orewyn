//! Taming a wolf: a client feeds it bones, tells it to stand and sit, is followed by it
//! and finds it its own again after a restart.

mod summoned;

use crate::common::clock::{InGame, hurry};
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other, Seen, TestClient};

use crate::common;
use crate::mobs_anger::fight;
use crate::mobs_hurt::until;
use common::building::{joined, registry_id, rejoined, start, with_mobs, world};
use common::mobs::byte;
use common::worlds::{self, none_in, others_nothing_for};

/// The entity event of a try that tamed.
const HEARTS: i8 = 7;
/// That of a try that did not.
const SMOKE: i8 = 6;
/// The entity event of a death.
const DIES: i8 = 3;
/// The flags of a tamed animal, and their bits.
const FLAGS: u8 = 18;
const SITS: i8 = 0x01;
pub(crate) const TAMED: i8 = 0x04;

fn config(dir: Option<&Path>) -> String {
    with_mobs(&world("survival", 0.5, dir))
}

fn wolf_in(seen: &[Other]) -> Option<i32> {
    let wanted = registry_id("entity_type", "wolf");
    seen.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    })
}

/// The flags of the wolf, as they were last told.
pub(crate) fn flags(seen: &[Other], wolf: i32) -> Option<i8> {
    byte(seen, wolf, FLAGS)
}

/// Where the wolf was last seen along x.
fn x_of(seen: &[Other], wolf: i32) -> Option<f64> {
    seen.iter().rev().find_map(|o| match o {
        Other::Moved { id, position, .. } if *id == wolf => Some(position.0),
        _ => None,
    })
}

async fn click(client: &mut TestClient, wolf: i32) {
    client
        .use_entity(wolf, InteractionHand::MainHand)
        .await
        .unwrap();
}

/// Clicks the wolf, and waits for it to sit or to stand.
async fn order(client: &mut TestClient, wolf: i32, sits: bool) {
    let wanted = if sits { TAMED | SITS } else { TAMED };
    click(client, wolf).await;
    let mut seen = Vec::new();
    until(client, &mut seen, |s| flags(s, wolf) == Some(wanted)).await;
}

/// Ann, who has tamed the wolf beside her; it sits.
pub(crate) async fn tamed(config: &str) -> (Instance, TestClient, i32) {
    tamed_as(config, "").await
}

/// [`tamed`], with a wolf summoned with `data`.
async fn tamed_as(config: &str, data: &str) -> (Instance, TestClient, i32) {
    let instance = start(config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let wolf = tame(&instance, &mut ann, data).await;
    (instance, ann, wolf)
}

/// Waits for the hearts or the smoke of one try to tame. Returns whether it tamed.
async fn answered(ann: &mut TestClient, seen: &mut Vec<Other>, wolf: i32) -> bool {
    let from = seen.len();
    for _ in 0..50 {
        seen.extend(ann.others_in(Duration::from_millis(100)).await.unwrap());
        for o in &seen[from..] {
            match o {
                Other::Signalled(id, HEARTS) if *id == wolf => return true,
                Other::Signalled(id, SMOKE) if *id == wolf => return false,
                _ => {}
            }
        }
    }
    false
}

/// Summons a wolf with `data` for Ann to tame; it sits.
pub(crate) async fn tame(instance: &Instance, ann: &mut TestClient, data: &str) -> i32 {
    instance.command("give Ann bone 64");
    instance.command(&format!("summon wolf 1.5 63 0.5 {data}"));
    let mut seen = Vec::new();
    until(ann, &mut seen, |s| wolf_in(s).is_some()).await;
    let wolf = wolf_in(&seen).unwrap();
    let hearts = Other::Signalled(wolf, HEARTS);
    // One bone in three tames it.
    for _ in 0..60 {
        // It may have strolled off.
        instance.command("tp Ann @e[type=wolf,limit=1]");
        seen.extend(ann.others_in(Duration::from_millis(200)).await.unwrap());
        click(ann, wolf).await;
        // A second bone before the answer to this one would tell a tamed wolf to stand.
        if answered(ann, &mut seen, wolf).await {
            break;
        }
    }
    until(ann, &mut seen, |s| {
        s.contains(&hearts) && flags(s, wolf) == Some(TAMED | SITS)
    })
    .await;
    wolf
}

#[tokio::test]
async fn a_tamed_wolf_sits_until_told_and_then_follows_its_owner() {
    let (instance, mut ann, wolf) = tamed(&config(None)).await;
    instance.command("tp Ann 0.5 63 0.5");
    ann.others_in(Duration::from_secs(1)).await.unwrap();

    // It sits, so it stays where it is when she walks off.
    instance.command("tp Ann 30.5 63 0.5");
    let left = |o: &Other| x_of(std::slice::from_ref(o), wolf).is_some_and(|x| x >= 10.0);
    others_nothing_for(&mut ann, 3_000, left).await;

    instance.command("tp Ann @e[type=wolf,limit=1]");
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    order(&mut ann, wolf, false).await;
    // Far from her, it jumps to a place near her.
    instance.command("tp Ann 40.5 63 0.5");
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| {
        x_of(s, wolf).is_some_and(|x| (36.0..45.0).contains(&x))
    })
    .await;
    // Nearer than that, it walks to her.
    instance.command("tp Ann 51.5 63 0.5");
    until(&mut ann, &mut seen, |s| {
        x_of(s, wolf).is_some_and(|x| x > 47.0)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wolf_takes_orders_from_its_owner_only() {
    hurry();
    let (instance, mut ann, wolf) = tamed(&config(None)).await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("tp Bob @e[type=wolf,limit=1]");
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    worlds::until(&mut bob, read, |got| {
        got.iter().any(|s| matches!(s, Seen::Teleport { .. }))
    })
    .await;
    click(&mut bob, wolf).await;
    let stood = |o: &Other| flags(std::slice::from_ref(o), wolf).is_some_and(|f| f & SITS == 0);
    others_nothing_for(&mut ann, 2_000, stood).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_tamed_wolf_is_still_its_owners_and_sits_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let (instance, _ann, _) = tamed(&config).await;
    instance.shutdown().await;

    let (instance, mut ann) = rejoined(&config).await;
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| {
        wolf_in(s).is_some_and(|w| flags(s, w) == Some(TAMED | SITS))
    })
    .await;
    let wolf = wolf_in(&seen).unwrap();
    instance.command("tp Ann @e[type=wolf,limit=1]");
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    order(&mut ann, wolf, false).await;
    order(&mut ann, wolf, true).await;
    instance.shutdown().await;
}

fn is_message(f: &Fought) -> bool {
    matches!(f, Fought::Translated(_))
}

/// Waits two seconds in which the client must be told no system message.
async fn untold(client: &mut TestClient) {
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    none_in(client, 2_000, read, is_message).await;
}

/// Kills the wolf, and waits for Bob to see it die.
async fn kill_wolf(instance: &Instance, bob: &mut TestClient, wolf: i32) {
    // Ann stands where the wolf strolled to, which the lava can reach.
    instance.command("tp Ann -12.5 63 -12.5");
    instance.command("tp @e[type=wolf,limit=1] 5.5 63 5.5");
    instance.command("setblock 5 63 5 lava");
    let died = Other::Signalled(wolf, DIES);
    until(bob, &mut Vec::new(), |s| s.contains(&died)).await;
}

/// Ann with the wolf that she tamed, summoned with `data`, and Bob, who joins after.
async fn witnessed(data: &str) -> (Instance, TestClient, TestClient, i32) {
    let (instance, ann, wolf) = tamed_as(&config(None), data).await;
    let bob = joined(&instance, "Bob").await;
    (instance, ann, bob, wolf)
}

#[tokio::test]
async fn only_the_owner_is_told_that_a_tamed_wolf_died() {
    hurry();
    let (instance, mut ann, mut bob, wolf) = witnessed("{CustomName:'Rex'}").await;
    kill_wolf(&instance, &mut bob, wolf).await;
    let mut got = fight(&mut ann, |s| s.iter().any(is_message)).await;
    got.retain(is_message);
    let lava = Fought::Translated("death.attack.lava(Rex)".to_owned());
    assert_eq!(got, [lava]);
    untold(&mut ann).await;
    untold(&mut bob).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn no_owner_is_told_while_death_messages_are_off() {
    hurry();
    let (instance, mut ann, mut bob, wolf) = witnessed("").await;
    instance.command("gamerule show_death_messages false");
    kill_wolf(&instance, &mut bob, wolf).await;
    untold(&mut ann).await;
    instance.shutdown().await;
}
