//! A plugin turns the text of its command arguments into values.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::building::item;
use common::inventory::{Player, some};
use common::lists::Lists;
use common::plugins;
use common::worlds::join;
use orewyn::tools::testclient::auth::offline_uuid;

async fn run(ann: &mut Player, line: &str) -> Vec<String> {
    ann.client.command(line).await.unwrap();
    ann.wait(500).await
}

#[tokio::test]
async fn a_plugin_reads_components_items_predicates_and_particles() {
    let dir = plugins::package_of("orewyn_test_command_values");
    let instance = plugins::start(&dir, "").await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    ann.wait(300).await;

    let told = run(
        &mut ann,
        r#"shout {text:"Hi ",extra:[{text:"you",bold:true}]}"#,
    )
    .await;
    // The test client marks bold words with `*`.
    assert_eq!(told, ["Hi *you*"]);
    let told = run(&mut ann, r#"shout {selector:"@a"}"#).await;
    assert!(told[0].contains("not a text component"), "{told:?}");

    run(
        &mut ann,
        "gift diamond_sword[damage=3,custom_name='My sword']",
    )
    .await;
    let held = ann.own.at(36).map(|s| (s.item, s.damage));
    assert_eq!(held, Some((item("diamond_sword"), 3)));
    run(&mut ann, "gift stick").await;
    assert_eq!(ann.own.at(37), some("stick", 1));

    assert_eq!(run(&mut ann, "zap *[damage=4]").await, ["zapped 0"]);
    assert_eq!(
        run(&mut ann, "zap diamond_sword[damage=3]").await,
        ["zapped 1"]
    );
    assert_eq!(ann.own.at(36), None);
    assert_eq!(ann.own.at(37), some("stick", 1));

    let told = run(&mut ann, "spark dust{color:[1.0,0.0,0.0],scale:2.0}").await;
    assert_eq!(told, ["dust Dust { color: Rgb(255, 0, 0), scale: 2.0 }"]);
    let told = run(&mut ann, r#"spark block{block_state:"stone"}"#).await;
    assert!(told[0].starts_with("block Block("), "{told:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_resolves_words_of_its_own_for_a_source_that_it_changed() {
    let lists = Lists::new("values-resolve");
    let id = offline_uuid("Ann");
    let ops = format!(r#"[{{"uuid":"{id}","name":"Ann","level":2}}]"#);
    lists.write("ops.json", &ops);
    let dir = plugins::package_of("orewyn_test_command_values");
    let instance = plugins::start(&dir, &lists.toml()).await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    let (client, _) = join(&instance, "Bob").await;
    let mut bob = Player::new(client);
    ann.wait(300).await;
    bob.wait(300).await;

    let line = "chain @e[type=cow,limit=1] ^ ^ ^2";
    assert_eq!(run(&mut ann, line).await, ["No entity was found"]);
    instance.command("summon cow 0 70 0");
    ann.wait(500).await;
    // Yaw 90 looks west, so two blocks ahead of the changed position are two less in x.
    let told = run(&mut ann, line).await;
    assert_eq!(told, [r#"7 ["minecraft:cow"] 8.5 70.0 10.5"#]);
    // A source of level 0 takes no selector, as a typed command does not.
    let told = run(&mut bob, line).await;
    assert!(told[0].contains("Selector not allowed"), "{told:?}");
    instance.shutdown().await;
}
