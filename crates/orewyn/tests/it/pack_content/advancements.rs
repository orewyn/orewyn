//! The advancements of a data pack: a client sees and earns them, gets their rewards, and
//! keeps them while the pack is away.

use crate::common::clock::InGame;
use crate::common::scene;
use crate::common::scene::start;
use std::path::Path;
use std::time::Duration;

use crate::common;

use common::building::world;
use common::folders::pack_meta;
use common::inventory::{Player, some};
use common::logs;
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::BookSeen;

use super::put;
use crate::advancements::{Told, saved};

/// An advancement that is done when the player has a `from`.
fn having(parent: Option<&str>, from: &str, rewards: &str) -> String {
    let parent = parent.map_or_else(String::new, |p| format!(r#""parent": "{p}","#));
    format!(
        r#"{{{parent}
            "display": {{"icon": {{"id": "minecraft:{from}"}}, "title": "{from}",
                "description": "Have a {from}"}},
            "criteria": {{"have": {{"trigger": "minecraft:inventory_changed",
                "conditions": {{"items": [{{"items": "minecraft:{from}"}}]}}}}}},
            "rewards": {rewards}}}"#
    )
}

fn pack(folder: &Path) {
    pack_meta(folder, "p");
    put(
        folder,
        "t/advancement/root.json",
        &having(None, "stick", "{}"),
    );
    let rewards = r#"{"experience": 7, "loot": ["t:prize"], "recipes": ["t:gem"],
        "function": "t:done"}"#;
    let child = having(Some("t:root"), "apple", rewards);
    put(folder, "t/advancement/child.json", &child);
    let replaced = having(None, "dirt", "{}");
    put(folder, "minecraft/advancement/story/root.json", &replaced);
    let unknown = having(None, "no_such_item", "{}");
    put(folder, "t/advancement/unknown.json", &unknown);
    let prize = r#"{"pools": [{"rolls": 1,
        "entries": [{"type": "minecraft:item", "name": "minecraft:emerald"}]}]}"#;
    put(folder, "t/loot_table/prize.json", prize);
    let gem = r#"{"type": "minecraft:crafting_shapeless", "ingredients": ["minecraft:dirt"],
        "result": {"id": "minecraft:diamond", "count": 1}}"#;
    put(folder, "t/recipe/gem.json", gem);
    put(
        folder,
        "t/function/done.mcfunction",
        "scene tell @a rewarded",
    );
}

/// A player who has just joined, and what it was told of its advancements.
async fn joined(instance: &Instance) -> (Player, Told) {
    let (client, _) = join(instance, "Ann").await;
    (Player::new(client), Told::default())
}

/// Listens until the client has both advancements and the reward of the child: the
/// experience, the loot, the recipe and what the function says. The rewards are sent before
/// the advancement is, so one loop takes everything.
async fn rewarded(ann: &mut Player, told: &mut Told) {
    let made = some("diamond", 1).map(|s| (s.item, s.count));
    for _ in 0..200 {
        let got = ann.client.seen_in(Duration::from_millis(100)).await;
        let got = got.unwrap();
        told.take(got.clone());
        ann.take(got);
        let done = told.has_of("minecraft:story/root", "have") && told.has_of("t:child", "have");
        let experience = ann.experience.is_some_and(|(_, total)| total == 7);
        let loot = (0..46).any(|slot| ann.own.at(slot) == some("emerald", 1));
        let recipe = ann.book.iter().any(|b| match b {
            BookSeen::Added { recipes, .. } => recipes.iter().any(|r| r.result == made),
            _ => false,
        });
        if done && experience && loot && recipe && told.said("rewarded") {
            return;
        }
    }
    panic!("no reward: {:?} {:#?}", ann.experience, logs::lines());
}

#[tokio::test]
async fn a_pack_adds_and_replaces_advancements_that_are_kept() {
    logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    pack(&folder);
    let config = world("survival", 0.5, Some(&folder));
    let instance = start(&config, "stone").await;
    let left_out = "an advancement of a data pack is left out";
    assert!(logs::has_line(&[left_out, "t:unknown"]));
    let (mut ann, mut told) = joined(&instance).await;

    scene::give(&instance, "Ann", "dirt", 1);
    scene::give(&instance, "Ann", "stick", 1);
    scene::give(&instance, "Ann", "apple", 1);
    rewarded(&mut ann, &mut told).await;
    for shown in ["minecraft:story/root", "t:root", "t:child"] {
        assert!(told.toast(shown), "{shown}");
    }
    // So that nothing is earned again at the next join.
    scene::clear(&instance, "Ann");
    ann.wait(400).await;
    drop(ann);
    instance.shutdown().await;

    // Without the pack, nothing of it is there, and its progress is kept.
    let away = dir.path().join("away");
    std::fs::rename(folder.join("datapacks/p"), &away).unwrap();
    let instance = start(&config, "stone").await;
    let (ann, _) = joined(&instance).await;
    drop(ann);
    instance.shutdown().await;
    let file = saved(&folder);
    assert!(file["t:child"]["criteria"]["have"].is_string(), "{file:#}");

    std::fs::rename(&away, folder.join("datapacks/p")).unwrap();
    let instance = start(&config, "stone").await;
    let (mut ann, mut told) = joined(&instance).await;
    told.hear_of(&mut ann.client, "t:child", "have").await;
    instance.shutdown().await;
}
