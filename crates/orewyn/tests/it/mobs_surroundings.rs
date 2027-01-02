//! What the surroundings do to farm animals: a client sees a cow burn and leave cooked meat,
//! and sees it hurt by a fall, by water over its head and by a block around its eyes.

use crate::common::clock::hurry;
use crate::common::scene;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::looting;
use crate::mobs_hurt::{config, next, ranch, scene_ranch, spawned, until};
use crate::mobs_provider_looks::at;
use common::building::{joined, registry_id, rejoined, start};
use common::mobs::{byte, dropped};
use common::worlds::no_others_for;

/// The shared flags of an entity, and the bit of the flames.
const FLAGS: u8 = 0;
const ON_FIRE: i8 = 1;
/// The entity event of a death.
const DIES: i8 = 3;

/// Watches the cow until it is hurt.
async fn hurt(ann: &mut TestClient, cow: i32) -> Vec<Other> {
    next(ann, |s| s.contains(&Other::Damaged(cow))).await
}

async fn ranch_with(commands: &[&str]) -> (Instance, TestClient, i32) {
    let (instance, ann, cow) = ranch(&config(None)).await;
    for command in commands {
        instance.command(command);
    }
    (instance, ann, cow)
}

#[tokio::test]
async fn a_cow_in_lava_burns_and_leaves_cooked_meat() {
    let (instance, mut ann, cow) = ranch_with(&["setblock 1 63 0 lava"]).await;
    let mut seen = next(&mut ann, |s| s.contains(&Other::Signalled(cow, DIES))).await;
    let cooked = registry_id("item", "cooked_beef");
    until(&mut ann, &mut seen, |s| {
        byte(s, cow, FLAGS).is_some_and(|flags| flags & ON_FIRE != 0)
            && dropped(s).contains(&cooked)
    })
    .await;
    let raw = |o: &Other| looting::dropped(std::slice::from_ref(o), "beef") > 0;
    seen.extend(no_others_for(&mut ann, 1_000, raw).await);
    let flames = byte(&seen, cow, FLAGS).map(|flags| flags & ON_FIRE);
    assert_eq!(flames, Some(ON_FIRE), "{seen:#?}");
    let items = dropped(&seen);
    assert!(items.contains(&cooked), "{seen:#?}");
    assert!(!items.contains(&registry_id("item", "beef")), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_that_falls_far_is_killed_by_the_landing() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon cow 1.5 80 0.5");
    let mut seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    seen.extend(next(&mut ann, |s| s.contains(&Other::Signalled(cow, DIES))).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_goat_is_not_hurt_by_a_fall_that_hurts_a_cow() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon goat 1.5 75 0.5");
    instance.command("summon cow 1.5 75 2.5");
    let mut seen = next(&mut ann, |s| {
        !spawned(s, "goat").is_empty() && !spawned(s, "cow").is_empty()
    })
    .await;
    let (goat, cow) = (spawned(&seen, "goat")[0], spawned(&seen, "cow")[0]);
    seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await);
    let hurt = |o: &Other| *o == Other::Damaged(goat);
    seen.extend(no_others_for(&mut ann, 1_000, hurt).await);
    assert!(!seen.contains(&Other::Damaged(goat)), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_with_its_eyes_in_a_block_suffocates() {
    let (instance, mut ann, cow) = ranch_with(&["setblock 1 64 0 stone"]).await;
    hurt(&mut ann, cow).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_held_under_water_drowns() {
    let (instance, mut ann, cow) = ranch_with(&[
        "fill 0 63 -1 2 66 1 glass",
        "fill 1 63 0 1 65 0 water",
        "setblock 1 66 0 oak_slab[type=top,waterlogged=true]",
    ])
    .await;
    // Its air lasts 15 seconds.
    hurt(&mut ann, cow).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_zombie_held_under_water_outlasts_a_cow() {
    let (instance, mut ann, cow) = ranch_with(&[
        "fill 0 63 -1 4 66 1 glass",
        "fill 1 63 0 1 65 0 water",
        "fill 3 63 0 3 65 0 water",
        "setblock 1 66 0 oak_slab[type=top,waterlogged=true]",
        "setblock 3 66 0 oak_slab[type=top,waterlogged=true]",
        "summon zombie 3.5 63 0.5",
    ])
    .await;
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| !spawned(s, "zombie").is_empty()).await;
    let zombie = spawned(&seen, "zombie")[0];
    // Both have air for 15 seconds, and the cow drowns after it.
    until(&mut ann, &mut seen, |s| {
        s.contains(&Other::Signalled(cow, DIES))
    })
    .await;
    assert!(!seen.contains(&Other::Damaged(zombie)), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_that_burned_is_put_out_in_time_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let (instance, mut ann, cow) = ranch(&config).await;
    instance.command("setblock 1 63 0 fire");
    let burns = |s: &[Other]| byte(s, cow, FLAGS).is_some_and(|flags| flags & ON_FIRE != 0);
    next(&mut ann, burns).await;
    instance.command("setblock 1 63 0 air");
    // It must outlive its fire.
    instance.command("effect give @e[type=cow] fire_resistance 600");
    instance.shutdown().await;

    let (instance, mut ann) = rejoined(&config).await;
    let mut seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    // What it was saved with runs out, so no flames stay on it for ever.
    let out = |s: &[Other]| byte(s, cow, FLAGS).is_some_and(|flags| flags & ON_FIRE == 0);
    until(&mut ann, &mut seen, out).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_chicken_that_falls_far_is_not_hurt() {
    hurry();
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon chicken 1.5 75 0.5");
    let mut seen = next(&mut ann, |s| !spawned(s, "chicken").is_empty()).await;
    let chicken = spawned(&seen, "chicken")[0];
    // It flaps down 12 blocks in 6 seconds at most.
    let landed = |s: &[Other]| at(s, chicken).is_some_and(|p| p.1 < 63.1);
    until(&mut ann, &mut seen, landed).await;
    let hurt = |o: &Other| *o == Other::Damaged(chicken);
    seen.extend(no_others_for(&mut ann, 1_000, hurt).await);
    assert!(!seen.contains(&Other::Damaged(chicken)), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_that_walks_through_a_berry_bush_is_scratched() {
    let (instance, mut ann, cow) = scene_ranch(&config(None)).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    // She holds wheat in place of the sword.
    scene::clear(&instance, "Ann");
    scene::teleport(&instance, "@e[type=cow,limit=1]", [9.5, 63.0, 0.5]);
    scene::stack(&instance, "Ann", "wheat");
    let walks = |s: &[Other]| at(s, cow).is_some_and(|p| p.0 < 9.0);
    next(&mut ann, walks).await;
    // A cow sets out around bushes, so they grow up around it on its way.
    scene::fill(&instance, [2, 62, -2], [10, 62, 2], "grass_block");
    scene::fill(
        &instance,
        [2, 63, -2],
        [10, 63, 2],
        "sweet_berry_bush[age=3]",
    );
    hurt(&mut ann, cow).await;
    instance.shutdown().await;
}
