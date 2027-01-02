//! Which deaths count as a player's, for the drops that only those give (issue #2123).

use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::{Other, TestClient};

use super::{config, next, spawned};
use crate::common;
use crate::enchanted_tools::{self, equip};
use crate::looting::dropped;
use common::building::joined;
use common::mobs::removed;
use common::worlds::watch;

/// A rabbit drops its foot one time in ten, and only for a player's kill. So many of them
/// leave none behind only if none of their deaths counts as one.
const RABBITS: usize = 80;

fn gone(seen: &[Other]) -> usize {
    let removed = seen.iter().filter_map(|o| match o {
        Other::Removed(ids) => Some(ids.len()),
        _ => None,
    });
    removed.sum()
}

async fn with_ann() -> (Instance, TestClient) {
    let instance = scene::start(&config(None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

#[tokio::test]
async fn a_mob_that_no_player_hurt_drops_nothing_meant_for_a_player() {
    let (instance, mut ann) = with_ann().await;
    for n in 0..RABBITS {
        let (x, z) = (n % 10, 4 + n / 10);
        let at = [x, z].map(|v| f64::from(u8::try_from(v).unwrap()) + 0.5);
        scene::summon(&instance, "rabbit", [at[0], 75.0, at[1]], "");
    }
    let seen = watch(&instance, &mut ann, |s| {
        spawned(s, "rabbit").len() == RABBITS && gone(s) >= RABBITS
    })
    .await;
    assert!(dropped(&seen, "rabbit_hide") > 0, "{seen:?}");
    assert_eq!(dropped(&seen, "rabbit_foot"), 0, "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mob_that_falls_soon_after_a_players_hit_drops_what_a_players_kill_gives() {
    let (instance, mut ann) = with_ann().await;
    for _ in 0..RABBITS {
        scene::summon(&instance, "rabbit", [1.5, 63.0, 0.5], "");
        let seen = next(&mut ann, |s| !spawned(s, "rabbit").is_empty()).await;
        let rabbit = spawned(&seen, "rabbit")[0];
        // Her bare hand takes one point of its three, and the fall takes the rest.
        ann.attack(rabbit).await.unwrap();
        next(&mut ann, |s| s.contains(&Other::Damaged(rabbit))).await;
        scene::teleport(&instance, "@e[type=rabbit,limit=1]", [1.5, 80.0, 0.5]);
        let mut seen = next(&mut ann, |s| removed(s, rabbit)).await;
        seen.extend(ann.others_in(Duration::from_millis(100)).await.unwrap());
        if dropped(&seen, "rabbit_foot") > 0 {
            instance.shutdown().await;
            return;
        }
    }
    panic!("no rabbit foot");
}

/// Fire Aspect in the enchantment registry.
const FIRE_ASPECT: (i32, i32) = (10, 2);
/// A chicken has four health, which one arrow of a full draw takes.
const SHOTS: u8 = 20;

#[tokio::test]
async fn an_arrow_cooks_no_meat_for_the_enchantment_of_the_hand_that_shot_it() {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = enchanted_tools::ann(&instance).await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    // Vanilla reads Fire Aspect off the entity that hit: the arrow, which holds nothing.
    equip(&instance, &mut ann, 36, "bow", FIRE_ASPECT, 0).await;
    scene::give(&instance, "Ann", "arrow", 64);
    ann.wait(600).await;
    // Facing south and a little down, at a chicken three blocks away.
    let look = (0.0, 22.0);
    for _ in 0..SHOTS {
        ann.client
            .use_item(InteractionHand::MainHand, look, 1)
            .await
            .unwrap();
        ann.client
            .seen_in(Duration::from_millis(1200))
            .await
            .unwrap();
        // Summoned at the end of the draw, so that it has no time to walk off.
        scene::summon(&instance, "chicken", [0.5, 63.0, 3.5], "");
        next(&mut ann.client, |s| !spawned(s, "chicken").is_empty()).await;
        ann.client
            .dig(
                PlayerActionKind::ReleaseUseItem,
                [0, 0, 0],
                BlockFace::Down,
                0,
            )
            .await
            .unwrap();
        let seen = ann
            .client
            .others_in(Duration::from_millis(1500))
            .await
            .unwrap();
        assert_eq!(dropped(&seen, "cooked_chicken"), 0, "{seen:?}");
        if dropped(&seen, "chicken") > 0 {
            instance.shutdown().await;
            return;
        }
        scene::kill(&instance, "@e[type=chicken]");
        ann.wait(1500).await;
    }
    panic!("no arrow killed a chicken");
}
