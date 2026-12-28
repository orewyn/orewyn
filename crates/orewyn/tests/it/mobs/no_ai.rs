//! `NoAI`: a mob with it neither thinks nor moves by itself, as in vanilla, also after a
//! restart. A lit creeper with it still explodes (issue #2367).

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{joined, start};

use crate::mobs_hurt::{config, hunt, next, spawned};

/// Whether `seen` takes the entity `id` away from where it appeared. The instance also tells of
/// one that stays where it is, at a position that the protocol rounds.
fn moved(seen: &[Other], id: i32) -> bool {
    let start = seen.iter().find_map(|o| match o {
        Other::Spawned {
            id: at, position, ..
        } if *at == id => Some(*position),
        _ => None,
    });
    let away = |(x, y, z): (f64, f64, f64)| {
        start.is_none_or(|s| (x - s.0).abs() + (y - s.1).abs() + (z - s.2).abs() > 0.01)
    };
    seen.iter().any(|o| {
        matches!(o, Other::Moved { id: at, position, .. }
            if *at == id && away(*position))
    })
}

/// Summons a mob 3 blocks above the floor and returns its ID and what was seen with it.
async fn above(
    instance: &orewyn::instance::Instance,
    ann: &mut TestClient,
    kind: &str,
    data: &str,
) -> (i32, Vec<Other>) {
    instance.command(&format!("summon {kind} 2.5 66 0.5 {data}"));
    let seen = next(ann, |s| !spawned(s, kind).is_empty()).await;
    (spawned(&seen, kind)[0], seen)
}

#[tokio::test]
async fn a_mob_with_no_ai_hangs_where_it_is_also_after_a_hit_and_a_restart() {
    let save = tempfile::tempdir().unwrap();
    let config = config(Some(save.path()));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let (cow, mut seen) = above(&instance, &mut ann, "cow", "{NoAI:1b}").await;
    ann.attack(cow).await.unwrap();
    seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await);
    seen.extend(ann.others_for(Duration::from_secs(2)).await.unwrap());
    assert!(!moved(&seen, cow), "{seen:#?}");
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // What came with the join is gone, so she leaves and comes back to see the cow.
    instance.command("tp Ann 1000.5 63 0.5");
    ann.others_for(Duration::from_secs(2)).await.unwrap();
    instance.command("tp Ann 0.5 63 0.5");
    let mut seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    seen.extend(ann.others_for(Duration::from_secs(2)).await.unwrap());
    assert!(!moved(&seen, cow), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lit_creeper_with_no_ai_still_explodes() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("gamemode creative Ann");
    instance.command("give Ann flint_and_steel");
    let (creeper, _) = above(&instance, &mut ann, "creeper", "{NoAI:1b}").await;
    instance.command("tp Ann 1.5 66 0.5");
    ann.use_entity(creeper, InteractionHand::MainHand)
        .await
        .unwrap();
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&creeper));
    next(&mut ann, |s| s.iter().any(gone)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_halves_of_a_slime_with_no_ai_have_it_too() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("gamerule spawn_mobs false");
    instance.command("gamemode creative Ann");
    instance.command("give Ann netherite_sword");
    let (slime, _) = above(&instance, &mut ann, "slime", "{NoAI:1b,Size:1}").await;
    let mut seen = hunt("slime", &instance, &mut ann, slime).await;
    seen.extend(ann.others_for(Duration::from_secs(2)).await.unwrap());
    let children = spawned(&seen, "slime");
    assert!(!children.is_empty(), "{seen:#?}");
    for child in children {
        assert!(!moved(&seen, child), "{seen:#?}");
    }
    instance.shutdown().await;
}
