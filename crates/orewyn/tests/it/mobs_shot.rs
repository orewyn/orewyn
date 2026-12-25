//! Arrows, tridents, snowballs and explosions on farm animals (issue #1181).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::bows::shoot;
use crate::mobs_hurt::{config, next, ranch, spawned};

/// Towards positive x and down at the body of the cow, three blocks away.
const AT_THE_COW: (f32, f32) = (-90.0, 12.0);

/// Ann with `held` in her hand, and a cow three blocks to the east.
async fn range(held: &str) -> (Instance, TestClient, i32) {
    let (instance, mut ann, cow) = ranch(&config(None)).await;
    instance.command("clear Ann");
    instance.command(&format!("give Ann {held}"));
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    ann.others_for(Duration::from_millis(600)).await.unwrap();
    (instance, ann, cow)
}

/// Puts the cow, which wanders, back in the line of fire.
pub(crate) fn line_up(instance: &Instance) {
    instance.command("tp @e[type=cow,limit=1] 3.5 63 0.5");
}

/// Walls on both sides of the line of fire, so that the cow, which wanders, cannot leave it.
pub(crate) fn lane(instance: &Instance) {
    for wall in ["0 63 -1 4 64 -1", "0 63 1 4 64 1", "4 63 0 4 64 0"] {
        instance.command(&format!("fill {wall} glass"));
    }
}

fn gone(seen: &[Other], cow: i32) -> bool {
    seen.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&cow)))
}

#[tokio::test]
async fn arrows_kill_a_cow_which_drops_what_it_has() {
    let (instance, mut ann, cow) = range("bow").await;
    lane(&instance);
    instance.command("give Ann arrow 8");
    let mut seen = Vec::new();
    // A full draw does 6 to 11 of its 10 health.
    for _ in 0..4 {
        if seen.contains(&Other::Signalled(cow, 3)) {
            break;
        }
        line_up(&instance);
        shoot(&mut ann, AT_THE_COW, 1100).await;
        // A hurt cow runs for 2 seconds; it stands still for the next shot after that.
        seen.extend(ann.others_for(Duration::from_secs(3)).await.unwrap());
    }
    seen.extend(ann.others_for(Duration::from_secs(2)).await.unwrap());
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    assert!(seen.contains(&Other::Signalled(cow, 3)), "{seen:#?}");
    assert!(gone(&seen, cow), "{seen:#?}");
    assert!(!spawned(&seen, "item").is_empty(), "{seen:#?}");
    assert!(!spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_snowball_hurts_a_cow() {
    let (instance, mut ann, cow) = range("snowball").await;
    lane(&instance);
    line_up(&instance);
    ann.use_item(InteractionHand::MainHand, AT_THE_COW, 1)
        .await
        .unwrap();
    next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_thrown_trident_hurts_a_cow() {
    let (instance, mut ann, cow) = range("trident").await;
    lane(&instance);
    line_up(&instance);
    shoot(&mut ann, AT_THE_COW, 700).await;
    next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_explosion_kills_a_cow_that_stands_by_it() {
    let (instance, mut ann, cow) = range("stick").await;
    // Out of reach of the blast, and near enough to watch it.
    instance.command("tp Ann 12.5 63 0.5");
    instance.command("setblock 3 63 2 tnt");
    // The fuse burns for 4 seconds; the cow is put beside it just before the end.
    instance.command("setblock 3 63 3 redstone_block");
    ann.others_for(Duration::from_millis(3400)).await.unwrap();
    line_up(&instance);
    let seen = next(&mut ann, |s| gone(s, cow)).await;
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    assert!(!spawned(&seen, "item").is_empty(), "{seen:#?}");
    // No player lit it, so there is no experience.
    assert!(spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}
