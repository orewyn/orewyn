//! `host:entities/any.damage-at` and `damage-by`: the knockback comes from the point or the
//! entity, and the death message names who caused the hit (ADR-0658).

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common::building::{joined, start_plugins};
use crate::common::plugins;
use crate::mobs_hurt::{config, next, spawned};

/// Longer than the invulnerability after a hit, so that the next one knocks back again.
const BETWEEN_HITS: Duration = Duration::from_secs(1);

async fn fight(client: &mut TestClient, done: impl Fn(&Fought) -> bool) {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !seen.iter().any(&done) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(client.fought_in(Duration::from_millis(100)).await.unwrap());
    }
}

/// A velocity along x, to the east when `toward` is 1 and to the west when it is -1.
fn pushed(f: &Fought, toward: f64) -> bool {
    matches!(f, Fought::Velocity { velocity, .. } if velocity.0 * toward > 0.1)
}

fn died(f: &Fought, message: &str) -> bool {
    matches!(f, Fought::Died(m) if m == message)
}

#[tokio::test]
async fn a_hit_knocks_back_from_its_origin_and_names_its_cause() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::summon(&instance, "cow", [3.5, 63.0, 0.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];

    // A point to the west of the cow pushes it east.
    instance.command("hit-at @e[type=cow] 1 -3");
    next(&mut ann, |s| {
        s.iter().any(
            |o| matches!(o, Other::Moved { id, position, .. } if *id == cow && position.0 > 3.7),
        )
    })
    .await;

    instance.command("hit-at Ann 2 -3");
    fight(&mut ann, |f| pushed(f, 1.0)).await;
    clock::sleep(BETWEEN_HITS).await;
    // The cow is to the east of Ann.
    instance.command("hit-by Ann 2 @e[type=cow] @e[type=cow]");
    fight(&mut ann, |f| pushed(f, -1.0)).await;

    let mut bob = joined(&instance, "Bob").await;
    instance.command("hit-by Bob 100 @e[type=cow] @e[type=cow]");
    fight(&mut bob, |f| died(f, "death.attack.mob(Bob,Cow)")).await;
    clock::sleep(BETWEEN_HITS).await;
    // The cow touches her, and Bob is behind it, as a shooter is behind an arrow.
    instance.command("hit-by Ann 100 @e[type=cow] Bob");
    fight(&mut ann, |f| died(f, "death.attack.mob(Ann,Bob)")).await;
    instance.shutdown().await;
}
