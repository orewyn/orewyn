//! `host:nbt`: a plugin reads, merges and removes a path of the data of an entity, a player
//! and a command storage (ADR-0727).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};
use tokio::time::Instant;

use crate::common::building::{joined, providers};
use crate::common::plugins;

fn config(dir: &plugins::Dir, world: &Path) -> orewyn::config::Config {
    let path = world.display().to_string();
    // The test makes an operator, and the default file would land in the checkout.
    let ops = world.with_file_name("ops.json").display().to_string();
    let extra = format!(
        "ops-file = {ops:?}\ngamemode = \"creative\"\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
         storage = \"vanilla:anvil\"\npath = {path:?}\nspawn = [0.5, 63.0, 0.5]\n"
    );
    plugins::config(dir, &extra)
}

async fn start(dir: &plugins::Dir, world: &Path) -> Instance {
    let flat = providers("stone");
    let config = config(dir, world);
    let instance = Instance::start_full(&config, Vec::new(), None, &flat);
    instance.await.unwrap()
}

/// Runs the read `line` until `ann` is told `wanted`: a change shows from the tick after it.
async fn read(ann: &mut TestClient, line: &str, wanted: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        ann.command(line).await.unwrap();
        let seen = ann.seen_for(Duration::from_millis(300)).await.unwrap();
        let told: Vec<_> = seen
            .iter()
            .filter_map(|s| match s {
                Seen::Message(m) => Some(m.as_str()),
                _ => None,
            })
            .collect();
        if told.contains(&wanted) {
            return;
        }
        assert!(Instant::now() < deadline, "{wanted}: {told:?}");
    }
}

#[tokio::test]
async fn a_plugin_reads_merges_and_removes_the_data_of_an_entity_a_player_and_a_storage() {
    let dir = plugins::package_of("orewyn_test_nbt_data");
    let world = dir.path.join("world");
    let instance = start(&dir, &world).await;
    let mut ann = joined(&instance, "Ann").await;

    instance.command("op Ann");

    // An entity.
    instance.command("summon cow 3.5 63 0.5");
    read(
        &mut ann,
        "nbt-get @e[type=cow] Pos[0]",
        "Pos[0]: [Double(3.5)]",
    )
    .await;
    ann.command("nbt-merge @e[type=cow] {Health:5f,note:'kept'}")
        .await
        .unwrap();
    read(
        &mut ann,
        "nbt-get @e[type=cow] Health",
        "Health: [Float(5.0)]",
    )
    .await;
    read(
        &mut ann,
        "nbt-get @e[type=cow] note",
        r#"note: [String("kept")]"#,
    )
    .await;
    ann.command("nbt-set @e[type=cow] Pos[0] 8.5d")
        .await
        .unwrap();
    read(
        &mut ann,
        "nbt-get @e[type=cow] Pos[0]",
        "Pos[0]: [Double(8.5)]",
    )
    .await;
    ann.command("nbt-remove @e[type=cow] note").await.unwrap();
    read(&mut ann, "nbt-get @e[type=cow] note", "note: []").await;

    // A player.
    ann.command("nbt-merge Ann {Health:7f,mine:{a:1,b:2}}")
        .await
        .unwrap();
    read(&mut ann, "nbt-get Ann Health", "Health: [Float(7.0)]").await;
    read(&mut ann, "nbt-get Ann mine.a", "mine.a: [Int(1)]").await;
    ann.command("nbt-remove Ann mine.a").await.unwrap();
    read(&mut ann, "nbt-get Ann mine.a", "mine.a: []").await;
    ann.command("nbt-set Ann Inventory [{Slot:0b,id:'minecraft:stone',count:3}]")
        .await
        .unwrap();
    let id = r#"Inventory[0].id: [String("minecraft:stone")]"#;
    read(&mut ann, "nbt-get Ann Inventory[0].id", id).await;

    // A command storage.
    ann.command("nbt-box-merge {round:3,old:true}")
        .await
        .unwrap();
    read(&mut ann, "nbt-box-get round", "round: [Int(3)]").await;
    ann.command("nbt-box-remove old").await.unwrap();
    read(&mut ann, "nbt-box-get old", "old: []").await;
    drop(ann);
    instance.shutdown().await;

    // The storage is saved with the default world.
    assert!(world.join("data/test/command_storage.dat").exists());
    let instance = start(&dir, &world).await;
    let mut ann = joined(&instance, "Ann").await;
    read(&mut ann, "nbt-box-get round", "round: [Int(3)]").await;
    read(&mut ann, "nbt-get Ann mine.b", "mine.b: [Int(2)]").await;
    instance.shutdown().await;
}
