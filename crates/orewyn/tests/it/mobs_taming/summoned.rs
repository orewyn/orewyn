//! A mob summoned with an owner or in love has both at once, without a save between. A tamed
//! wolf has the health that its provider gives a tamed one.

use std::time::Duration;

use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::auth::offline_uuid;

use super::{config, order, tamed, until, wolf_in};
use crate::common::building::{joined, registry_id, start};
use crate::common::clock::{InGame, hurry};
use crate::common::worlds::no_others_for;

#[tokio::test]
async fn a_wolf_summoned_with_an_owner_takes_their_orders() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let id = offline_uuid("Ann").into_bytes();
    let parts = id.as_chunks::<4>().0.iter();
    let owner: Vec<String> = parts
        .map(|&part| i32::from_be_bytes(part).to_string())
        .collect();
    let owner = owner.join(",");
    instance.command(&format!(
        "summon wolf 1.5 63 0.5 {{Owner:[I;{owner}],Sitting:1b}}"
    ));
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| wolf_in(s).is_some()).await;
    let wolf = wolf_in(&seen).unwrap();
    order(&mut ann, wolf, false).await;
    order(&mut ann, wolf, true).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn two_cows_summoned_in_love_have_a_calf() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon cow 2.5 63 0.5 {InLove:600}");
    instance.command("summon cow 2.5 63 2.5 {InLove:600}");
    let cow = registry_id("entity_type", "cow");
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| {
        let cows = s
            .iter()
            .filter(|o| matches!(o, Other::Spawned { kind, .. } if *kind == cow));
        cows.count() >= 3
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_tamed_wolf_has_more_health() {
    hurry();
    let (instance, mut ann, wolf) = tamed(&config(None)).await;
    instance.command("give Ann iron_sword");
    let mut seen = Vec::new();
    // Two swings of 6 would kill a wild one, which has 8 health.
    for _ in 0..2 {
        // Longer than the cooldown of a sword and the invulnerability after a hit.
        ann.others_in(Duration::from_millis(900)).await.unwrap();
        instance.command("tp Ann @e[type=wolf,limit=1]");
        ann.others_in(Duration::from_millis(200)).await.unwrap();
        ann.attack(wolf).await.unwrap();
        let mut after = Vec::new();
        until(&mut ann, &mut after, |s| s.contains(&Other::Damaged(wolf))).await;
        seen.extend(after);
    }
    let death = Other::Signalled(wolf, 3);
    seen.extend(no_others_for(&mut ann, 3_000, |o| *o == death).await);
    assert!(!seen.contains(&death), "{seen:#?}");
    instance.shutdown().await;
}
