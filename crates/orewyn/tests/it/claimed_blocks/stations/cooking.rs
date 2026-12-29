//! Claimed campfires, and recipes of other plugins in claimed stations
//! ([ADR-0665](../../../../../../docs/adr/ADR-0665-the-smelt-hook-runs-campfires.md),
//! [ADR-0666](../../../../../../docs/adr/ADR-0666-plugins-ask-what-recipes-make.md)).

use super::{BLOCK, open, place, put, start_in, stations, stations_and};
use crate::common::building::{item, joined};
use crate::common::clock::hurry;
use crate::common::inventory::{Player, some};

#[tokio::test]
async fn a_claimed_campfire_takes_and_drops_what_its_plugin_says() {
    hurry();
    for block in ["campfire", "soul_campfire"] {
        let dir = stations();
        let save = tempfile::tempdir().unwrap();
        let instance = start_in(&dir, &save.path().join("world")).await;
        let mut ann = Player::new(joined(&instance, "Ann").await);
        place(&instance, &mut ann, block, &["beef", "cobblestone"]).await;
        // Vanilla cooks beef, the plugin does not.
        ann.client.select_slot(1).await.unwrap();
        ann.use_on(BLOCK).await;
        ann.wait(300).await;
        assert_eq!(ann.own.total(item("beef")), 1, "{block}");
        ann.client.select_slot(2).await.unwrap();
        ann.use_on(BLOCK).await;
        ann.wait(300).await;
        assert_eq!(ann.own.total(item("cobblestone")), 0, "{block}");
        // 100 ticks, then it drops and Ann, who stands beside the fire, walks into it.
        ann.wait(7_000).await;
        instance.command("tp Ann 2.5 63.5 0.5");
        ann.wait(2_000).await;
        assert_eq!(ann.own.total(item("diamond")), 1, "{block}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_claimant_cooks_what_other_plugins_add() {
    hurry();
    let manifest = "id = \"test:recipes\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:recipes/write\"]\n\
         [events.\"orewyn:recipe/load\"]\n";
    let dir = stations_and(&[("orewyn_test_recipes", &[manifest.to_owned()])]);
    let save = tempfile::tempdir().unwrap();
    let instance = start_in(&dir, &save.path().join("world")).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    // The added smelting recipe turns dirt into gold, the added campfire one a stick into
    // an emerald.
    open(&instance, &mut ann, "furnace", &["dirt", "coal"]).await;
    put(&mut ann, 30, 2).await;
    ann.until(|p| p.screen().at(2) == some("gold_ingot", 1))
        .await;
    ann.close().await;
    instance.command("clear Ann");
    instance.command("setblock 2 63 0 campfire");
    instance.command("give Ann stick");
    ann.wait(500).await;
    ann.client.select_slot(0).await.unwrap();
    ann.use_on(BLOCK).await;
    ann.wait(300).await;
    assert_eq!(ann.own.total(item("stick")), 0);
    ann.wait(4_000).await;
    instance.command("tp Ann 2.5 63.5 0.5");
    ann.wait(2_000).await;
    assert_eq!(ann.own.total(item("emerald")), 1);
    instance.shutdown().await;
}
