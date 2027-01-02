//! Rabbits: a client sees the coat of one, and what it leaves when it dies.

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use crate::common;
use common::building::{joined, start};

use crate::common::scene;
use crate::mobs_hurt::{config, hunt, next, spawned};

/// The index of a rabbit's coat.
const COAT: u8 = 18;

#[tokio::test]
async fn a_dead_rabbit_drops_what_it_has() {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    instance.command("summon rabbit 1.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "rabbit").is_empty()).await;
    let rabbit = spawned(&seen, "rabbit")[0];
    // It has 3 health, so one swing of the sword kills it.
    let seen = hunt("rabbit", &instance, &mut ann, rabbit).await;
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
