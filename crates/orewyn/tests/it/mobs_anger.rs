//! Angry wolves: a client hurts one, which runs up and bites it with the wolves near by,
//! until it dies or their anger ends. A tamed one does not turn on its owner.

use crate::common::clock;
use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use common::building::{joined, start};
use common::worlds::no_others_for;

use crate::mobs_hurt::{config, next, spawned};
use crate::mobs_taming::tamed;

/// The metadata of `Wolf`: the game time at which its anger ends.
const ANGER_END: u8 = 22;
/// Longer than the cooldown of a sword and the invulnerability after a hit.
const BETWEEN_SWINGS: Duration = Duration::from_millis(900);

/// Ann in survival with `count` wolves beside her.
async fn pack(count: usize) -> (Instance, TestClient, Vec<i32>) {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for _ in 0..count {
        instance.command("summon wolf 1.5 63 0.5");
    }
    let seen = next(&mut ann, |s| spawned(s, "wolf").len() == count).await;
    let wolves = spawned(&seen, "wolf");
    (instance, ann, wolves)
}

/// Everything that a fight shows until `done` holds for it.
pub(crate) async fn fight(
    client: &mut TestClient,
    done: impl Fn(&[Fought]) -> bool,
) -> Vec<Fought> {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !done(&seen) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(client.fought_in(Duration::from_millis(100)).await.unwrap());
    }
    seen
}

/// When the anger of the wolf ends, as it was last told.
fn anger_end(seen: &[Other], wolf: i32) -> Option<i64> {
    seen.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == wolf => {
            values.iter().find_map(|value| match value {
                (ANGER_END, EntityDataValue::Long { value }) => Some(value.0),
                _ => None,
            })
        }
        _ => None,
    })
}

#[tokio::test]
async fn a_hurt_wolf_and_those_near_it_bite_until_the_player_dies() {
    hurry();
    let (instance, mut ann, wolves) = pack(2).await;
    ann.attack(wolves[0]).await.unwrap();

    // A bite takes 3 health on easy, the difficulty of the world. Only the first one is
    // sure to leave a known health: regeneration moves what the later ones leave.
    let seen = fight(&mut ann, |s| s.contains(&Fought::Health(17.0))).await;
    let bitten =
        |f: &Fought| matches!(f, Fought::Damaged { cause: Some(id), .. } if wolves.contains(id));
    assert!(seen.iter().any(bitten), "{seen:#?}");

    let seen = fight(&mut ann, |s| s.iter().any(|f| matches!(f, Fought::Died(_)))).await;
    let died = Fought::Died("death.attack.mob(Ann,Wolf)".to_owned());
    assert!(seen.contains(&died), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn every_wolf_near_the_hurt_one_gets_angry_too() {
    let (instance, mut ann, wolves) = pack(2).await;
    ann.attack(wolves[0]).await.unwrap();

    next(&mut ann, |s| {
        wolves
            .iter()
            .all(|&w| anger_end(s, w).is_some_and(|end| end > 0))
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wolf_calms_down_after_a_while() {
    hurry();
    let (instance, mut ann, wolves) = pack(1).await;
    let wolf = wolves[0];
    ann.attack(wolf).await.unwrap();
    let seen = next(&mut ann, |s| anger_end(s, wolf).is_some_and(|end| end > 0)).await;
    assert!(seen.contains(&Other::Damaged(wolf)), "{seen:#?}");

    // Too far for it to find a way; it is angry for 39 seconds at most.
    instance.command("tp Ann 40.5 63 0.5");
    let mut seen = Vec::new();
    let deadline = clock::now() + Duration::from_secs(60);
    while anger_end(&seen, wolf) != Some(-1) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(ann.others_in(Duration::from_secs(1)).await.unwrap());
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_tamed_wolf_has_more_health_and_does_not_turn_on_its_owner() {
    hurry();
    let (instance, mut ann, wolf) = tamed(&config(None)).await;
    instance.command("give Ann iron_sword");
    let mut seen = Vec::new();
    // Two swings of 6 would kill a wild one, which has 8 health.
    for _ in 0..2 {
        ann.others_in(BETWEEN_SWINGS).await.unwrap();
        instance.command("tp Ann @e[type=wolf,limit=1]");
        ann.others_in(Duration::from_millis(200)).await.unwrap();
        ann.attack(wolf).await.unwrap();
        seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(wolf))).await);
    }
    let death = Other::Signalled(wolf, 3);
    let turns = |o: &Other| *o == death || anger_end(std::slice::from_ref(o), wolf).is_some();
    seen.extend(no_others_for(&mut ann, 3_000, turns).await);

    assert!(!seen.contains(&death), "{seen:#?}");
    assert!(anger_end(&seen, wolf).is_none(), "{seen:#?}");
    instance.shutdown().await;
}
