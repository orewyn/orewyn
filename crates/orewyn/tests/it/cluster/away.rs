//! A plugin changes a player who is away through the claim of the service instance, and
//! not while another instance holds them (ADR-3754).

use crate::common::lists::{Lists, run};
use crate::common::{plugins, scene};
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Seen, TestClient};

use super::play::join;
use super::players::cluster_with;
use super::switch::switch;

/// Runs `line` until `ann` is told `wanted`: a release reaches the service in its own time.
async fn told_in_time(ann: &mut TestClient, line: &str, wanted: &str) {
    let mut seen = Vec::new();
    for _ in 0..30 {
        seen = run(ann, line).await;
        if seen
            .iter()
            .any(|s| matches!(s, Seen::Message(m) if m == wanted))
        {
            return;
        }
    }
    panic!("{wanted}: {seen:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_changes_a_player_who_is_away_from_the_cluster() {
    let dir = tempfile::tempdir().unwrap();
    let package = scene::add(plugins::package_of("orewyn_test_nbt_data"));
    let line = format!(
        "plugins = {{ dir = {:?}, cache-dir = {:?}, approve-all-permissions = true }}\n",
        package.path.display().to_string(),
        dir.path().join("plugin-cache").display().to_string()
    );
    let ops = Lists::new("players-away");
    let cluster = cluster_with(dir.path(), &ops, &line, ["", ""]).await;
    let mut ann = join(cluster.proxy.local_addr(), "Ann").await;
    let bob = join(cluster.proxy.local_addr(), "Bob").await;
    let uuid = offline_uuid("Bob");
    let held = "Health: another instance holds the player";
    let health = format!("nbt-away-get {uuid} Health");

    switch(&mut ann, "instance game-2").await;
    told_in_time(&mut ann, &health, held).await;
    drop(bob);
    told_in_time(&mut ann, &health, "Health: [Float(20.0)]").await;
    let stone = r#"[{Slot:0b,id:"minecraft:stone",count:3}]"#;
    run(&mut ann, &format!("nbt-away-set {uuid} Inventory {stone}")).await;
    let count = format!("nbt-away-get {uuid} Inventory[0].count");
    told_in_time(&mut ann, &count, "Inventory[0].count: [Int(3)]").await;

    // The change is there when they join another instance.
    switch(&mut ann, "instance game-1").await;
    let back = join(cluster.proxy.local_addr(), "Bob").await;
    let own = "Inventory[0].count: [Int(3)]";
    told_in_time(&mut ann, "nbt-get Bob Inventory[0].count", own).await;
    drop((ann, back));
    cluster.stop().await;
}
