//! Fish and squids on land: a client sees one suffocate and drop what it leaves.

use crate::common::clock::hurry;

use crate::common;
use common::building::{joined, registry_id, start};
use common::mobs::removed;
use common::mobs::{dropped, spawned as count};

use crate::mobs_hurt::{config, next, spawned};

#[tokio::test]
async fn a_cod_on_land_suffocates_and_drops_itself() {
    hurry();
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon cod 10.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "cod").is_empty()).await;
    let cod = spawned(&seen, "cod")[0];

    // 15 seconds of air, then 2 damage a second against a health of 3.
    let seen = next(&mut ann, |s| removed(s, cod) && count(s, "item") > 0).await;
    let fish = registry_id("item", "cod");
    assert!(dropped(&seen).contains(&fish), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn squids_on_land_suffocate_and_drop_their_ink() {
    hurry();
    for (kind, ink) in [("squid", "ink_sac"), ("glow_squid", "glow_ink_sac")] {
        let instance = start(&config(None), "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        instance.command(&format!("summon {kind} 8.5 63 0.5"));
        let seen = next(&mut ann, |s| !spawned(s, kind).is_empty()).await;
        let squid = spawned(&seen, kind)[0];

        // 15 seconds of air, then 2 damage a second against a health of 10.
        let seen = next(&mut ann, |s| removed(s, squid) && count(s, "item") > 0).await;
        assert!(
            dropped(&seen).contains(&registry_id("item", ink)),
            "{seen:#?}"
        );
        instance.shutdown().await;
    }
}
