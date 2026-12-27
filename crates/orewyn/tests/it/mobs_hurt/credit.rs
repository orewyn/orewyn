//! Which deaths count as a player's, for the drops that only those give (issue #2123).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use super::{config, next, spawned};
use crate::common;
use crate::looting::dropped;
use common::building::{joined, start};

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
    let instance = start(&config(None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

#[tokio::test]
async fn a_mob_that_no_player_hurt_drops_nothing_meant_for_a_player() {
    let (instance, mut ann) = with_ann().await;
    for n in 0..RABBITS {
        let (x, z) = (n % 10, 4 + n / 10);
        instance.command(&format!("summon rabbit {x}.5 75 {z}.5"));
    }
    let mut seen = next(&mut ann, |s| {
        spawned(s, "rabbit").len() == RABBITS && gone(s) >= RABBITS
    })
    .await;
    seen.extend(ann.others_for(Duration::from_millis(500)).await.unwrap());
    assert!(dropped(&seen, "rabbit_hide") > 0, "{seen:?}");
    assert_eq!(dropped(&seen, "rabbit_foot"), 0, "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mob_that_falls_soon_after_a_players_hit_drops_what_a_players_kill_gives() {
    let (instance, mut ann) = with_ann().await;
    for _ in 0..RABBITS {
        instance.command("summon rabbit 1.5 63 0.5");
        let seen = next(&mut ann, |s| !spawned(s, "rabbit").is_empty()).await;
        let rabbit = spawned(&seen, "rabbit")[0];
        // Her bare hand takes one point of its three, and the fall takes the rest.
        ann.attack(rabbit).await.unwrap();
        next(&mut ann, |s| s.contains(&Other::Damaged(rabbit))).await;
        instance.command("tp @e[type=rabbit,limit=1] 1.5 80 0.5");
        let removed = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&rabbit));
        let mut seen = next(&mut ann, |s| s.iter().any(removed)).await;
        seen.extend(ann.others_for(Duration::from_millis(100)).await.unwrap());
        if dropped(&seen, "rabbit_foot") > 0 {
            instance.shutdown().await;
            return;
        }
    }
    panic!("no rabbit foot");
}
