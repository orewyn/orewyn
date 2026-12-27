//! `NoAI`: a mob with it neither thinks nor moves by itself, as in vanilla, also after a
//! restart. A lit creeper with it still explodes (issue #2367).

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{joined, start};

use crate::mobs_hurt::{config, next, spawned};

/// Whether `seen` moves the entity `id`.
fn moved(seen: &[Other], id: i32) -> bool {
    seen.iter()
        .any(|o| matches!(o, Other::Moved { id: at, .. } if *at == id))
}

/// Summons a mob 4 blocks above the floor and returns its ID and what was seen with it.
async fn above(
    instance: &orewyn::instance::Instance,
    ann: &mut TestClient,
    kind: &str,
    data: &str,
) -> (i32, Vec<Other>) {
    instance.command(&format!("summon {kind} 2.5 67 0.5 {data}"));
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
    // One with AI falls from the same height.
    let (pig, fallen) = above(&instance, &mut ann, "pig", "").await;
    seen.extend(fallen);
    seen.extend(next(&mut ann, |s| moved(s, pig)).await);
    ann.attack(cow).await.unwrap();
    seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await);
    seen.extend(ann.others_for(Duration::from_secs(2)).await.unwrap());
    assert!(!moved(&seen, cow), "{seen:#?}");
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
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
    instance.command("tp Ann 1.5 67 0.5");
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
    let (slime, _) = above(&instance, &mut ann, "slime", "{NoAI:1b,Size:1}").await;
    instance.command("kill @e[type=slime]");
    let mut seen = next(&mut ann, |s| {
        spawned(s, "slime").iter().any(|&c| c != slime)
    })
    .await;
    seen.extend(ann.others_for(Duration::from_secs(2)).await.unwrap());
    for child in spawned(&seen, "slime") {
        assert!(child == slime || !moved(&seen, child), "{seen:#?}");
    }
    instance.shutdown().await;
}
