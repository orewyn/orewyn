//! `host:nbt` on the saved data of a player who is away (ADR-3754).

use orewyn::tools::testclient::auth::offline_uuid;

use super::{read, start};
use crate::common::building::joined;
use crate::common::{plugins, scene};

#[tokio::test]
async fn a_plugin_changes_a_player_who_is_away_and_a_join_meanwhile_gets_the_change() {
    let dir = scene::add(plugins::package_of("orewyn_test_nbt_data"));
    let world = dir.path.join("world");
    let instance = start(&dir, &world).await;
    let mut ann = joined(&instance, "Ann").await;
    let bob = offline_uuid("Bob");
    drop(joined(&instance, "Bob").await);

    // A player who is away.
    let stone = r#"[{Slot:0b,id:"minecraft:stone",count:3}]"#;
    ann.command(&format!("nbt-away-set {bob} Inventory {stone}"))
        .await
        .unwrap();
    let get = format!("nbt-away-get {bob} Inventory[0].id");
    let id = r#"Inventory[0].id: [String("minecraft:stone")]"#;
    read(&mut ann, &get, id).await;

    // One who never was here: answered, and no file is made.
    let nobody = offline_uuid("Nobody");
    ann.command(&format!("nbt-away-set {nobody} Health 5f"))
        .await
        .unwrap();
    let health = format!("nbt-away-get {nobody} Health");
    let never = "Health: no player with this UUID has been here";
    read(&mut ann, &health, never).await;
    let file = format!("players/data/{nobody}.dat");
    assert!(!world.join(file).exists());

    // A change and a join right after it: the join has the change.
    for count in 4..12 {
        let item = format!("{count}");
        ann.command(&format!("nbt-away-set {bob} Inventory[0].count {item}"))
            .await
            .unwrap();
        let back = joined(&instance, "Bob").await;
        let now = format!("Inventory[0].count: [Int({count})]");
        read(&mut ann, "nbt-get Bob Inventory[0].count", &now).await;
        drop(back);
        let gone = format!("nbt-away-get {bob} Inventory[0].count");
        read(&mut ann, &gone, &now).await;
    }
    drop(ann);
    instance.shutdown().await;
}
