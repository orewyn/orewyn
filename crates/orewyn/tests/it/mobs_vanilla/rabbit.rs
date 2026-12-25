//! Rabbits: a client sees one hop after its food, run from a player in survival mode, and
//! leave a hide and meat when it dies.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use crate::common;
use common::building::{HOTBAR, item, joined, start, world};

use crate::mobs_hurt::{config, next, spawned};

const HOP: i8 = 1;
/// The index of a rabbit's coat.
const COAT: u8 = 18;

#[tokio::test]
async fn a_rabbit_hops_to_a_player_with_a_carrot() {
    let config = world("creative", 0.5, None)
        .replace("generator", "physics = \"vanilla:physics\"\ngenerator");
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.set_creative_slot(HOTBAR, item("carrot")).await.unwrap();
    instance.command("summon rabbit 6.5 63 0.5");
    let mut seen = next(&mut ann, |s| !spawned(s, "rabbit").is_empty()).await;
    let rabbit = spawned(&seen, "rabbit")[0];

    let near = |o: &Other| {
        matches!(o, Other::Moved { id, position: (x, _, z), .. }
        if *id == rabbit && (x - 0.5).hypot(z - 0.5) < 3.5)
    };
    let deadline = Instant::now() + Duration::from_secs(40);
    while !seen.iter().any(near) {
        assert!(Instant::now() < deadline, "{seen:#?}");
        seen.extend(ann.others_for(Duration::from_millis(100)).await.unwrap());
    }
    assert!(seen.contains(&Other::Signalled(rabbit, HOP)), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_rabbit_runs_from_a_player_in_survival_mode() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon rabbit 3.5 63 0.5");

    let far = |o: &Other| {
        matches!(o, Other::Moved { position: (x, _, z), .. }
        if (x - 0.5).hypot(z - 0.5) > 6.0)
    };
    let seen = next(&mut ann, |s| s.iter().any(far)).await;
    assert_eq!(spawned(&seen, "rabbit").len(), 1, "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dead_rabbit_drops_what_it_has() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    instance.command("summon rabbit 1.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "rabbit").is_empty()).await;
    let rabbit = spawned(&seen, "rabbit")[0];
    // It has 3 health, so one swing kills it. It runs, so she goes after it until one lands.
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&rabbit));
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !seen.iter().any(gone) {
        assert!(Instant::now() < deadline, "{seen:#?}");
        seen.extend(ann.others_for(Duration::from_millis(900)).await.unwrap());
        if !seen.contains(&Other::Signalled(rabbit, 3)) {
            instance.command("tp Ann @e[type=rabbit,limit=1]");
            seen.extend(ann.others_for(Duration::from_millis(100)).await.unwrap());
            ann.attack(rabbit).await.unwrap();
        }
    }
    assert!(seen.contains(&Other::Signalled(rabbit, 3)), "{seen:#?}");
    // The meat always, the hide one time in two.
    assert!(!spawned(&seen, "item").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_rabbit_of_the_plains_is_brown_black_or_salt() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon rabbit 1.5 63 0.5");

    let coat = |o: &Other| match o {
        Other::Described { values, .. } => values.iter().find_map(|v| match v {
            (COAT, EntityDataValue::Int { value }) => Some(*value),
            _ => None,
        }),
        _ => None,
    };
    let seen = next(&mut ann, |s| s.iter().any(|o| coat(o).is_some())).await;
    let coat = seen.iter().find_map(coat).unwrap();
    assert!([0, 2, 5].contains(&coat.0), "{coat:?}");
    instance.shutdown().await;
}
