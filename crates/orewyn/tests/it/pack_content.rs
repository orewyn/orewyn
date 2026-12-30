//! The tags and recipes of a data pack, as a client meets them.

mod advancements;
mod clear;
mod combat;
mod number_providers;
mod plugins;
mod registry;
mod rules;

use std::path::Path;

use crate::common;

use common::building::{item, start, world};
use common::folders::pack_meta;
use common::inventory::{Player, some};
use common::logs;
use common::movement::PATIENCE;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{BookSeen, Configured, TestClient};
use tokio::time::Instant;

pub(crate) fn put(folder: &Path, file: &str, text: &str) {
    let path = folder.join("datapacks/p/data").join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A recipe of one `from` that makes `count` of `to`.
fn shapeless(from: &str, to: &str, count: u8) -> String {
    format!(
        r#"{{"type": "minecraft:crafting_shapeless", "ingredients": ["minecraft:{from}"],
            "result": {{"id": "minecraft:{to}", "count": {count}}}}}"#
    )
}

fn pack(folder: &Path) {
    pack_meta(folder, "p");
    put(
        folder,
        "t/recipe/gem.json",
        &shapeless("dirt", "diamond", 1),
    );
    let planks = shapeless("oak_log", "stick", 2);
    put(folder, "minecraft/recipe/oak_planks.json", &planks);
    let dirt = r#"{"values": ["minecraft:dirt"]}"#;
    put(folder, "minecraft/tags/item/planks.json", dirt);
    put(folder, "minecraft/tags/block/mineable/pickaxe.json", dirt);
    let only = r#"{"replace": true, "values": ["minecraft:dirt"]}"#;
    put(folder, "minecraft/tags/block/wool.json", only);
    put(folder, "t/recipe/torn.json", "{");
    let unknown = shapeless("no_such_item", "stick", 1);
    put(folder, "t/recipe/unknown.json", &unknown);
}

/// The ID of `name` in a built-in registry.
pub(crate) fn id(registry: &str, name: &str) -> i32 {
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"));
    let report = data.join(orewyn::version::VERSION_NAME);
    let report = std::fs::read(report.join("reports/registries.json")).unwrap();
    let report: serde_json::Value = serde_json::from_slice(&report).unwrap();
    let entry = &report[registry]["entries"][format!("minecraft:{name}")];
    i32::try_from(entry["protocol_id"].as_i64().unwrap()).unwrap()
}

pub(crate) fn tag<'a>(seen: &'a Configured, registry: &str, name: &str) -> &'a [i32] {
    let (_, tags) = seen.tags.iter().find(|(r, _)| r == registry).unwrap();
    &tags.iter().find(|(t, _)| t == name).unwrap().1
}

pub(crate) async fn join(instance: &Instance) -> (Player, Configured) {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.login("Ann", |_, _| {}).await.unwrap();
    let configured = client.configure(None).await.unwrap();
    client.join().await.unwrap();
    let mut player = Player::new(client);
    // What a join sends comes before anything that the console says after it.
    instance.command("say joined");
    let deadline = Instant::now() + PATIENCE;
    while !player.wait(100).await.iter().any(|m| m.ends_with("joined")) {
        assert!(Instant::now() < deadline, "{:#?}", logs::lines());
    }
    (player, configured)
}

/// Puts one `from` into the grid, waits for what it makes, takes it, and waits until the
/// book has a recipe of it. Vanilla's advancement for a log rewards it when the log arrives.
async fn craft(instance: &Instance, ann: &mut Player, from: &str, made: (&str, i32)) {
    instance.command("clear Ann");
    instance.command(&format!("give Ann {from}"));
    ann.until(|p| p.own.at(36) == some(from, 1)).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(0) == some(made.0, made.1)).await;
    ann.click(0, 0, 0, ContainerInput::QuickMove).await;
    let made = Some((item(made.0), made.1));
    let knows = |b: &BookSeen| match b {
        BookSeen::Added { recipes, .. } => recipes.iter().any(|r| r.result == made),
        _ => false,
    };
    ann.until(|p| p.book.iter().any(knows)).await;
}

#[tokio::test]
async fn a_pack_adds_and_replaces_recipes_and_tags() {
    logs::capture();
    let folder = tempfile::tempdir().unwrap();
    pack(folder.path());
    let config = world("survival", 0.5, Some(folder.path()));
    let instance = start(&config, "stone").await;
    let (mut ann, configured) = join(&instance).await;

    let planks = tag(&configured, "minecraft:item", "minecraft:planks");
    assert!(planks.contains(&id("minecraft:item", "dirt")));
    assert!(planks.contains(&id("minecraft:item", "oak_planks")));
    let dirt = id("minecraft:block", "dirt");
    let pickaxe = tag(&configured, "minecraft:block", "minecraft:mineable/pickaxe");
    assert!(pickaxe.contains(&dirt) && pickaxe.len() > 1);
    assert_eq!(
        tag(&configured, "minecraft:block", "minecraft:wool"),
        [dirt]
    );

    craft(&instance, &mut ann, "dirt", ("diamond", 1)).await;
    craft(&instance, &mut ann, "oak_log", ("stick", 2)).await;
    let left_out = "a file of a data pack is left out";
    assert!(logs::has_line(&[left_out, "data/t/recipe/torn.json"]));
    assert!(logs::has_line(&[
        "a recipe of a data pack is left out",
        "t:unknown"
    ]));
    instance.shutdown().await;
}
