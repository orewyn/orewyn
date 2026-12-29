//! A mob summoned with an owner or in love has both at once, without a save between.

use crate::common::clock::hurry;
use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::auth::offline_uuid;

use super::{config, order, until, wolf_in};
use crate::common::building::{joined, registry_id, start};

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
    hurry();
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
