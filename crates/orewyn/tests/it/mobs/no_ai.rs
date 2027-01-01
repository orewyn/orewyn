//! `NoAI`: a mob with it neither thinks nor moves by itself, as in vanilla, also after a
//! restart. A lit creeper with it still explodes (issue #2367).

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{joined, rejoined};
use common::mobs::removed;
use common::scene::{self, start};
use common::scene_fight;
use common::worlds::{no_others_for, watch};

use crate::mobs_hurt::{config, hunt, next, spawned, until};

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

/// Reads for two seconds more, in which none of `mobs` may move from where `seen` has it
/// appear.
async fn hangs(ann: &mut TestClient, seen: &mut Vec<Other>, mobs: &[i32]) {
    let before = seen.clone();
    let moves = |o: &Other| {
        let with = |&mob: &i32| {
            let appears = |a: &&Other| matches!(a, Other::Spawned { id, .. } if *id == mob);
            let mut of: Vec<Other> = before.iter().filter(appears).cloned().collect();
            of.push(o.clone());
            moved(&of, mob)
        };
        mobs.iter().any(with)
    };
    seen.extend(no_others_for(ann, 2_000, moves).await);
}

/// Summons a mob 3 blocks above the floor and returns its ID and what was seen with it.
async fn above(
    instance: &orewyn::instance::Instance,
    ann: &mut TestClient,
    kind: &str,
    data: &str,
) -> (i32, Vec<Other>) {
    scene::summon(instance, kind, [2.5, 66.0, 0.5], data);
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
    hangs(&mut ann, &mut seen, &[cow]).await;
    assert!(!moved(&seen, cow), "{seen:#?}");
    instance.shutdown().await;

    let (instance, mut ann) = rejoined(&config).await;
    let mut seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    hangs(&mut ann, &mut seen, &[cow]).await;
    assert!(!moved(&seen, cow), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lit_creeper_with_no_ai_still_explodes() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::gamemode(&instance, "Ann", "creative");
    scene::give(&instance, "Ann", "flint_and_steel", 1);
    let (creeper, _) = above(&instance, &mut ann, "creeper", "{NoAI:1b}").await;
    scene::teleport(&instance, "Ann", [1.5, 66.0, 0.5]);
    scene_fight::done(&instance, &mut ann).await;
    ann.use_entity(creeper, InteractionHand::MainHand)
        .await
        .unwrap();
    next(&mut ann, |s| removed(s, creeper)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_halves_of_a_slime_with_no_ai_have_it_too() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::gamerule(&instance, "spawn_mobs", false);
    scene::gamemode(&instance, "Ann", "creative");
    scene::give(&instance, "Ann", "netherite_sword", 1);
    let (slime, _) = above(&instance, &mut ann, "slime", "{NoAI:1b,Size:1}").await;
    let mut seen = hunt("slime", &instance, &mut ann, slime).await;
    until(&mut ann, &mut seen, |s| !spawned(s, "slime").is_empty()).await;
    // Every half is there once what was summoned after the first is.
    seen.extend(watch(&instance, &mut ann, |_: &[Other]| true).await);
    let children = spawned(&seen, "slime");
    hangs(&mut ann, &mut seen, &children).await;
    assert!(!children.is_empty(), "{seen:#?}");
    for child in children {
        assert!(!moved(&seen, child), "{seen:#?}");
    }
    instance.shutdown().await;
}
