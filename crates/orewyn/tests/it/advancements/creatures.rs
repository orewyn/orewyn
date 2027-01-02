//! Kills, built golems and withers, smithing trims and smoked hives earn advancements
//! (issue #1191).

use crate::common::clock::InGame;
use crate::common::folders::vanilla_advancements;
use crate::common::recipes;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::{GROUND, Told, earned, saved};
use crate::common::building::{give_ann, joined, place, start_plugins, with_mobs, world};
use crate::common::clients::only;
use crate::common::inventory::Player;
use crate::common::scene;
use crate::common::scene::start;
use crate::common::worlds::nothing_for;

/// On top of the ground.
const ABOVE: [i32; 3] = [2, 63, 0];

/// The id of the first entity that appears to `client`.
async fn appeared(client: &mut TestClient) -> i32 {
    for _ in 0..100 {
        let got = client.others_in(Duration::from_millis(100)).await.unwrap();
        let spawned = got.iter().find_map(|o| match o {
            Other::Spawned { id, .. } => Some(*id),
            _ => None,
        });
        if let Some(id) = spawned {
            return id;
        }
    }
    panic!("nothing appeared");
}

/// Swings at `target` after the cooldown of a sword, until it is surely dead. A hit
/// animal runs, so Ann goes after it as `follow` says.
async fn slay(instance: &Instance, client: &mut TestClient, target: i32, follow: &str) {
    for _ in 0..3 {
        client.others_in(Duration::from_millis(900)).await.unwrap();
        instance.command(follow);
        client.others_in(Duration::from_millis(200)).await.unwrap();
        client.attack(target).await.unwrap();
    }
    client.others_in(Duration::from_millis(500)).await.unwrap();
}

/// A survival world in `folder`, where mobs walk.
async fn arena(folder: &Path) -> (Instance, TestClient) {
    vanilla_advancements(folder);
    let config = with_mobs(&world("survival", 0.5, Some(folder)));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann netherite_sword");
    (instance, ann)
}

#[tokio::test]
async fn killing_an_animal_opens_the_adventure_tab() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let (instance, mut ann) = arena(&folder).await;
    instance.command("summon cow 1.5 63 0.5");
    let cow = appeared(&mut ann).await;
    slay(&instance, &mut ann, cow, "tp Ann @e[type=cow,limit=1]").await;
    instance.shutdown().await;
    earned(&saved(&folder), "adventure/root", "killed_something");
}

#[tokio::test]
async fn a_player_kill_counts_for_the_killer_and_the_killed() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let (instance, mut ann) = arena(&folder).await;
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    let bob_seen = appeared(&mut ann).await;
    slay(&instance, &mut ann, bob_seen, "tp Ann Bob").await;
    instance.shutdown().await;

    let files = std::fs::read_dir(folder.join("players/advancements")).unwrap();
    let mut criteria: Vec<String> = files
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .filter_map(|text| {
            let saved: serde_json::Value = serde_json::from_str(&text).unwrap();
            let root = saved["minecraft:adventure/root"]["criteria"].as_object()?;
            root.keys().next().cloned()
        })
        .collect();
    criteria.sort();
    assert_eq!(criteria, ["killed_by_something", "killed_something"]);
}

#[tokio::test]
async fn building_an_iron_golem_and_the_wither_earns_their_advancements() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = start(&world("creative", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let set = |[x, y, z]: [i32; 3], block: &str| {
        instance.command(&format!("setblock {x} {y} {z} {block}"));
    };
    set(ABOVE, "iron_block");
    for z in -1..=1 {
        set([2, 64, z], "iron_block");
    }
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    place(&mut ann, "carved_pumpkin", [2, 64, 0], 1).await;
    appeared(&mut ann).await;

    set([5, 63, 0], "soul_sand");
    for z in -1..=1 {
        set([5, 64, z], "soul_sand");
    }
    for z in [-1, 1] {
        set([5, 65, z], "wither_skeleton_skull");
    }
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    place(&mut ann, "wither_skeleton_skull", [5, 64, 0], 2).await;
    appeared(&mut ann).await;
    instance.shutdown().await;

    let saved = saved(&folder);
    earned(&saved, "adventure/summon_iron_golem", "summoned_golem");
    earned(&saved, "nether/summon_wither", "summoned");
}

#[tokio::test]
async fn trimming_armour_earns_its_advancement() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    recipes::pack(&folder);
    let instance = start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let items = [
        "smithing_table",
        "bolt_armor_trim_smithing_template",
        "iron_boots",
        "diamond",
    ];
    give_ann(&instance, &mut ann, &items).await;
    ann.use_on(GROUND).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(ABOVE).await;
    let window = ann.window();
    // Three inputs, the result and 27 main slots are before the hotbar.
    for from in [32, 33, 34] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    ann.wait(400).await;
    ann.click(window, 3, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    ann.close().await;

    instance.shutdown().await;

    let saved = saved(&folder);
    earned(
        &saved,
        "adventure/trim_with_any_armor_pattern",
        "armor_trimmed_minecraft:bolt_armor_trim_smithing_template_smithing_trim",
    );
}

/// An axolotl's help earns its advancement, and the same effect from nobody does not, also
/// while plugins are asked about the effect first.
async fn gifts_from_an_axolotl(instance: &Instance, mut ann: Player) {
    const EARNED: (&str, &str) = ("husbandry/kill_axolotl_target", "kill_axolotl_target");
    let mut told = Told::default();
    scene::summon(instance, "axolotl", [2.5, 63.0, 0.5], "");
    appeared(&mut ann.client).await;

    scene::effect(instance, "Ann", "regeneration", 10, 0);
    scene::cure(instance, "Ann", "");
    let id = format!("minecraft:{}", EARNED.0);
    nothing_for(&mut ann.client, 700, |seen| {
        matches!(seen, Seen::Advancements { obtained, .. } if obtained.iter().any(|o| o.0 == id))
    })
    .await;

    instance.command("scene gift Ann @e[type=axolotl,limit=1] regeneration");
    told.hear(&mut ann.client, EARNED.0, EARNED.1).await;
}

#[tokio::test]
async fn an_effect_from_a_mob_earns_what_asks_for_its_source() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let ann = Player::new(joined(&instance, "Ann").await);
    gifts_from_an_axolotl(&instance, ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_source_of_an_effect_is_kept_while_plugins_are_asked() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let plugins = scene::add(only("test:effects-see"));
    let instance = start_plugins(&plugins, &world("survival", 0.5, Some(&folder))).await;
    let ann = Player::new(joined(&instance, "Ann").await);
    gifts_from_an_axolotl(&instance, ann).await;
    instance.shutdown().await;
}
