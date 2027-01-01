//! The events that tell what a player did, with `vanilla:statistics` off, so that a plugin
//! can do the counting (issue #1619).

use crate::common::clock;
use crate::common::recipes;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, ContainerInput, PlayerActionKind,
};

use crate::common;
use crate::environment::{stand_at, teleported};
use crate::melee::{SURVIVAL, duel_on};

use common::building::{dig, item, standing, start_plugins, state_of, world};
use common::inventory::{Player, some};
use common::plugins;

/// Listens until the client was told each of `lines`.
async fn hear(ann: &mut Player, lines: &[&str]) {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut told = Vec::new();
    while !lines.iter().all(|l| told.iter().any(|m| m == l)) {
        let log = common::logs::lines;
        assert!(clock::now() < deadline, "{lines:?} {told:?} {:#?}", log());
        told.extend(ann.wait(100).await);
    }
}

#[tokio::test]
async fn a_plugin_hears_what_a_player_did_while_orewyn_counts_nothing() {
    let dir = scene::add(plugins::package_of("orewyn_test_deeds"))
        .toggle("vanilla:statistics", false)
        .toggle("vanilla:recipe-book", false);
    common::logs::capture();
    let folder = dir.path.join("world");
    recipes::pack(&folder);
    let instance = start_plugins(&dir, &world("survival", 0.5, Some(&folder))).await;
    let mut ann = standing(&instance, "Ann", 300).await;

    scene::give(&instance, "Ann", "dirt", 3);
    ann.until(|p| p.own.at(36) == some("dirt", 3)).await;
    dig(&mut ann.client, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    hear(&mut ann, &["dropped 1 minecraft:dirt"]).await;

    scene::block(&instance, [1, 63, 0], "torch");
    let torch = state_of("torch");
    ann.until(|p| p.client.block_at(1, 63, 0) == torch).await;
    let start = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, start, [1, 63, 0], 1).await;
    ann.client.move_to(1.5, 63.0, 0.5).await.unwrap();
    hear(
        &mut ann,
        &["mined minecraft:torch", "picked up 1 minecraft:torch"],
    )
    .await;

    // Onto the furnace: the screen that opens is what vanilla counts, and taking its
    // output tells the recipe that the furnace counted.
    scene::block(
        &instance,
        [-1, 63, 0],
        "furnace{Items:[{Slot:2b,id:\"minecraft:iron_ingot\",count:1}],RecipesUsed:{\"minecraft:iron_ingot_from_smelting_raw_iron\":1}}",
    );
    let furnace = state_of("furnace");
    ann.until(|p| {
        p.client.block_at(-1, 63, 0).is_some() && p.client.block_at(-1, 63, 0) == furnace
    })
    .await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    let top = BlockFace::Up;
    ann.client.use_item_on([-1, 63, 0], top, 2).await.unwrap();
    hear(&mut ann, &["interacted interact_with_furnace"]).await;
    let window = ann.window();
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    let smelted = "used recipe minecraft:iron_ingot_from_smelting_raw_iron";
    hear(&mut ann, &[smelted]).await;
    ann.client.close_window(window).await.unwrap();

    // A shift click on what the crafting grid of the inventory made.
    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "oak_log", 1);
    ann.until(|p| p.own.at(36) == some("oak_log", 1)).await;
    ann.pick(36).await;
    ann.click(0, 1, 0, ContainerInput::Pickup).await;
    ann.click(0, 0, 0, ContainerInput::QuickMove).await;
    let planks = [
        "crafted 4 minecraft:oak_planks",
        "used recipe minecraft:oak_planks",
    ];
    hear(&mut ann, &planks).await;

    // The last use of a tool: it is used and it breaks.
    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "flint_and_steel[damage=63]", 1);
    ann.until(|p| p.own.at(36).is_some()).await;
    ann.client.use_item_on([1, 62, 1], top, 3).await.unwrap();
    hear(&mut ann, &["broke minecraft:flint_and_steel"]).await;

    scene::give(&instance, "Ann", "dirt", 3);
    ann.until(|p| p.own.total(item("dirt")) == 3).await;

    // A fall of five blocks: two of them hurt. `teleported` puts Ann at x 0.5.
    scene::gamerule(&instance, "natural_health_regeneration", false);
    teleported(&instance, &mut ann.client, 68.0).await;
    stand_at(&mut ann.client, 65.5, false).await;
    ann.wait(100).await;
    stand_at(&mut ann.client, 63.0, true).await;
    hear(&mut ann, &["fell 5.0", "hurt 2.0"]).await;
    // A fall that kills.
    teleported(&instance, &mut ann.client, 93.0).await;
    stand_at(&mut ann.client, 63.0, true).await;
    hear(&mut ann, &["died by nothing", "dropped 3 minecraft:dirt"]).await;

    drop(ann);
    // vanilla:statistics is off, so nothing counted the leave.
    let deadline = clock::now() + Duration::from_secs(30);
    while !common::logs::has_line(&["quit with leave_game 0"]) {
        assert!(clock::now() < deadline, "{:#?}", common::logs::lines());
        clock::sleep(Duration::from_millis(50)).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stop_is_a_leave_that_a_plugin_counts() {
    let dir =
        scene::add(plugins::package_of("orewyn_test_deeds")).toggle("vanilla:statistics", false);
    let saved = tempfile::tempdir().unwrap();
    let folder = saved.path().join("world");
    let instance = start_plugins(&dir, &world("survival", 0.5, Some(&folder))).await;
    let _ann = standing(&instance, "Ann", 300).await;
    let _bob = standing(&instance, "Bob", 300).await;
    instance.shutdown().await;

    let files = std::fs::read_dir(folder.join("players/stats")).unwrap();
    let stats: Vec<String> = files
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .collect();
    assert_eq!(stats.len(), 2, "{stats:?}");
    let counted = |s: &String| s.contains(r#""minecraft:leave_game":1"#);
    assert!(stats.iter().all(counted), "{stats:?}");
}

#[tokio::test]
async fn a_blow_tells_both_players_what_it_cost() {
    let dir = scene::add(plugins::package_of("orewyn_test_deeds"));
    common::logs::capture();
    let instance = plugins::start(&dir, SURVIVAL).await;
    let mut d = duel_on(instance, 64.0).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let (mut ann, mut bob) = (Player::new(d.ann), Player::new(d.bob));
    hear(&mut ann, &["hit 1.0 true"]).await;
    hear(&mut bob, &["hurt 1.0"]).await;
    d.instance.shutdown().await;
}
