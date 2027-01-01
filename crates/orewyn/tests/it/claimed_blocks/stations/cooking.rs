//! Claimed campfires, and recipes of other plugins in claimed stations
//! ([ADR-0665](../../../../../../docs/adr/ADR-0665-the-smelt-hook-runs-campfires.md),
//! [ADR-0666](../../../../../../docs/adr/ADR-0666-plugins-ask-what-recipes-make.md)).

use orewyn::instance::Instance;
use orewyn::tools::testclient::BookSeen;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{BLOCK, open, place, put, start_in, stations, stations_and};
use crate::common::building::{item, joined};
use crate::common::clock::hurry;
use crate::common::inventory::{Player, some};
use crate::common::scene;

/// Waits until the fire drops one `name`, and walks into it.
async fn dropped_and_taken(instance: &Instance, ann: &mut Player, name: &str) {
    let taken = |p: &Player| p.own.total(item(name)) == 1;
    // It may land beside Ann, who takes it at once.
    ann.until(|p| taken(p) || p.client.entities().next().is_some())
        .await;
    scene::teleport(instance, "Ann", [2.5, 63.5, 0.5]);
    ann.until(taken).await;
}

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
        ann.stays(300, |p| p.own.total(item("beef")) == 1).await;
        ann.client.select_slot(2).await.unwrap();
        ann.use_on(BLOCK).await;
        ann.until(|p| p.own.total(item("cobblestone")) == 0).await;
        // 100 ticks, then it drops and Ann, who stands beside the fire, walks into it.
        dropped_and_taken(&instance, &mut ann, "diamond").await;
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
    scene::clear(&instance, "Ann");
    scene::block(&instance, BLOCK, "campfire");
    scene::give(&instance, "Ann", "stick", 1);
    ann.until(|p| p.own.total(item("stick")) == 1).await;
    ann.client.select_slot(0).await.unwrap();
    ann.use_on(BLOCK).await;
    ann.until(|p| p.own.total(item("stick")) == 0).await;
    dropped_and_taken(&instance, &mut ann, "emerald").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_take_from_a_claimed_furnace_unlocks_the_recipe_that_the_plugin_turned_on() {
    hurry();
    let kinds = "id = \"test:cooking-recipes\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:recipes/write\"]\n\
         [events.\"orewyn:recipe/load\"]\n";
    let deeds = "id = \"test:deeds\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:display/write\", \"host:progress/read\", \
         \"host:progress/write\"]\n\
         [events.\"orewyn:player/used-recipe\"]\nreact = true\n";
    let dir = stations_and(&[
        ("orewyn_test_cooking_recipes", &[kinds.to_owned()]),
        ("orewyn_test_deeds", &[deeds.to_owned()]),
    ]);
    // The plugin claims the furnace. The others cook the recipes that were turned on.
    for (block, input, result) in [
        ("furnace", "raw_iron", "iron_ingot"),
        ("blast_furnace", "raw_iron", "iron_ingot"),
        ("smoker", "beef", "cooked_beef"),
    ] {
        let save = tempfile::tempdir().unwrap();
        let instance = start_in(&dir, &save.path().join("world")).await;
        let mut ann = Player::new(joined(&instance, "Ann").await);
        open(&instance, &mut ann, block, &[input, "coal"]).await;
        put(&mut ann, 30, 2).await;
        ann.until(|p| p.screen().at(2) == some(result, 1)).await;
        ann.book.clear();
        let window = ann.window();
        ann.click(window, 2, 0, ContainerInput::QuickMove).await;
        // Listens before it waits for the book, as a wait for it drops what is told.
        if block == "furnace" {
            told(
                &mut ann,
                "used recipe minecraft:iron_ingot_from_smelting_raw_iron",
            )
            .await;
        }
        ann.until(|p| gained(p, result)).await;
        instance.shutdown().await;
    }
}

/// Listens until the client is told `wanted`.
async fn told(ann: &mut Player, wanted: &str) {
    for _ in 0..100 {
        if ann.wait(100).await.iter().any(|line| line == wanted) {
            return;
        }
    }
    panic!("not told: {wanted}");
}

/// Whether the client was told of a recipe in its book that makes one `result`.
fn gained(ann: &Player, result: &str) -> bool {
    let wanted = Some((item(result), 1));
    ann.book.iter().any(|seen| match seen {
        BookSeen::Added { recipes, .. } => recipes.iter().any(|r| r.result == wanted),
        _ => false,
    })
}
