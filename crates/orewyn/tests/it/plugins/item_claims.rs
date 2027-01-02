//! An `[items]` claim: a plugin makes any item edible and decides what finishing it does
//! (issue #3377). One on cooldown is not eaten (issue #4095).

use crate::common::folders::vanilla_advancements;
use crate::common::scene;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

use crate::bows::held_uses::shows;
use crate::common;
use common::building::{handled, joined, registry_id, standing, start_plugins, world};
use common::clients::{only, only_in};
use common::inventory::{Player, some};
use common::packages::packages_of;

async fn hears(ann: &mut Player, line: &str) {
    let mut told = Vec::new();
    for _ in 0..300 {
        told.extend(ann.wait(100).await);
        if told.iter().any(|m| m == line) {
            return;
        }
    }
    panic!("no {line:?}: {told:?}");
}

async fn use_item(ann: &mut Player, sequence: i32) {
    let hand = InteractionHand::MainHand;
    ann.client
        .use_item(hand, (0.0, 0.0), sequence)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_claimed_item_is_used_for_its_time_and_gives_only_what_its_plugin_gives() {
    let dir = scene::add(only("test:items-claim"));
    let saves = tempfile::tempdir().unwrap();
    let folder = saves.path().join("world");
    vanilla_advancements(&folder);
    let config = world("survival", 0.5, Some(&folder));
    let instance = start_plugins(&dir, &config).await;
    let mut ann = standing(&instance, "Ann", 300).await;
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    handled(&mut bob).await;

    // A stick, which the game cannot eat: others see the use, and letting go stops it.
    scene::give(&instance, "Ann", "stick", 1);
    ann.until(|p| p.own.at(36) == some("stick", 1)).await;
    use_item(&mut ann, 1).await;
    shows(&mut bob, 1, "using").await;
    ann.client.release_use_item(2).await.unwrap();
    shows(&mut bob, 0, "let go").await;
    assert_eq!(ann.own.at(36), some("stick", 1));
    use_item(&mut ann, 3).await;
    hears(&mut ann, "claim minecraft:stick ").await;
    ann.until(|p| p.own.at(36).is_none()).await;

    // A golden apple with a name: the plugin reads it, and the core's own effects stay away.
    scene::give(&instance, "Ann", "golden_apple[custom_name=\"Sour\"]", 1);
    ann.until(|p| p.own.at(36).is_some()).await;
    use_item(&mut ann, 4).await;
    hears(&mut ann, "claim minecraft:golden_apple Sour").await;
    ann.until(|p| p.own.at(36).is_none()).await;
    let absorption = registry_id("attribute", "max_absorption");
    ann.stays(500, |p| {
        p.attributes.get(&absorption).is_none_or(Vec::is_empty)
    })
    .await;
    instance.shutdown().await;
    // A claimed item is eaten for advancements as any other (issue #3724).
    // Ann and Bob each have a file, in no set order, and only Ann ate.
    let ate = std::fs::read_dir(folder.join("players/advancements"))
        .unwrap()
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .map(|file| serde_json::from_str::<serde_json::Value>(&file).unwrap())
        .any(|saved| {
            saved["minecraft:husbandry/balanced_diet"]["criteria"]["golden_apple"].is_string()
        });
    assert!(ate, "the claimed golden apple earned nothing");
}

#[tokio::test]
async fn a_claimed_item_on_cooldown_is_not_eaten() {
    // `test:vitals` puts the group on cooldown, and `test:items-claim` claims the stick.
    let packages = packages_of(&["orewyn_test_clients", "orewyn_test_vitals"]);
    let dir = scene::add(only_in(packages, "test:items-claim"));
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = standing(&instance, "Ann", 300).await;
    ann.client.command("body dash").await.unwrap();
    hears(&mut ann, "done dash").await;

    let stick = r#"stick[use_cooldown={seconds:1,cooldown_group:"test:dash"}]"#;
    scene::give(&instance, "Ann", stick, 1);
    ann.until(|p| p.own.at(36) == some("stick", 1)).await;
    use_item(&mut ann, 1).await;
    // Longer than the 20 ticks that the claim takes.
    ann.stays(2000, |p| p.own.at(36) == some("stick", 1)).await;
    instance.shutdown().await;
}
