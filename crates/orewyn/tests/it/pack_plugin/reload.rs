//! `host:data-packs/manage`: a plugin switches a pack off and on while a player is online.

use std::path::Path;

use orewyn::storage::anvil::WorldFolder;
use orewyn::tools::testclient::{BookSeen, Seen, TestClient};

use crate::common::building::{item, place, state};
use crate::common::folders::pack_meta;
use crate::common::worlds::{message, seen};

use super::{put, started};

/// A pack with a recipe, a block tag, a loot table and an advancement.
fn extra(world: &Path) {
    pack_meta(world, "extra");
    let file = |path: &str, text: &str| put(world, &format!("extra/data/t/{path}.json"), text);
    file(
        "recipe/thing",
        r#"{"type": "minecraft:crafting_shapeless", "ingredients": ["minecraft:dirt"],
            "result": {"id": "minecraft:diamond"}}"#,
    );
    file("tags/block/marked", r#"{"values": ["minecraft:stone"]}"#);
    file(
        "loot_table/prize",
        r#"{"pools": [{"rolls": 1, "entries": [
            {"type": "minecraft:item", "name": "minecraft:emerald"}]}]}"#,
    );
    file(
        "advancement/won",
        r#"{"display": {"icon": {"id": "minecraft:stone"}, "title": "Won",
            "description": "Won"}, "criteria": {"a": {"trigger": "minecraft:impossible"}}}"#,
    );
}

async fn told(client: &mut TestClient, line: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    client
        .seen_for(std::time::Duration::from_secs(2))
        .await
        .unwrap()
}

/// What the client sees of the tags that a reload sends, once the plugin is answered.
async fn reloaded(client: &mut TestClient, line: &str) -> (bool, Vec<Seen>) {
    let mut heard = told(client, line).await;
    // The packs are read beside the ticks, which takes a while in a debug build.
    for _ in 0..30 {
        if heard.iter().any(|s| matches!(s, Seen::Message(_))) {
            break;
        }
        let more = client.seen_for(std::time::Duration::from_secs(1)).await;
        heard.extend(more.unwrap());
    }
    assert!(heard.contains(&message("reloaded")), "{line}: {heard:?}");
    let marked = heard.iter().any(|s| {
        matches!(s, Seen::Tags(names) if names.contains(&"minecraft:block/t:marked".to_owned()))
    });
    (marked, heard)
}

/// Whether a recipe book that the client is told holds the pack's recipe.
fn knows(heard: &[Seen]) -> bool {
    let made = Some((item("diamond"), 1));
    heard.iter().any(|s| {
        matches!(s, Seen::Book(BookSeen::Added { recipes, .. })
            if recipes.iter().any(|r| r.result == made))
    })
}

fn toasts(heard: &[Seen]) -> bool {
    heard.iter().any(
        |s| matches!(s, Seen::Advancements { toasts, .. } if toasts.contains(&"t:won".to_owned())),
    )
}

#[tokio::test]
async fn a_plugin_switches_a_pack_off_and_on_while_players_are_online() {
    let (instance, mut ann, (dir, _lists)) = started("pack-reload", extra).await;
    let world = WorldFolder::new(dir.path.join("world"));
    let off = || world.read_data_packs().unwrap().disabled;
    ann.recipe_book = true;

    let heard = told(&mut ann, "recipe give Ann t:thing").await;
    assert!(knows(&heard), "{heard:?}");
    let heard = told(&mut ann, "pack-grant t:won").await;
    assert!(toasts(&heard), "{heard:?}");
    let heard = told(&mut ann, "pack-loot t:prize").await;
    assert!(
        heard.contains(&message("loot minecraft:emerald")),
        "{heard:?}"
    );
    // A recipe of a plugin, which a reload keeps.
    told(&mut ann, "pack-recipe").await;

    // The reload reads all again and keeps what is on.
    let (marked, heard) = reloaded(&mut ann, "pack-reload").await;
    assert!(marked && knows(&heard), "{heard:?}");

    let (marked, heard) = reloaded(&mut ann, "pack-none").await;
    assert!(!marked && !knows(&heard), "{heard:?}");
    assert_eq!(off(), ["file/extra"]);
    for (line, said) in [
        ("recipe give Ann t:thing", "Unknown recipe 't:thing'"),
        ("pack-grant t:won", "no advancement `t:won`"),
        ("pack-packs", "packs file/extra=false"),
    ] {
        let heard = told(&mut ann, line).await;
        assert!(heard.contains(&message(said)), "{line}: {heard:?}");
    }
    let heard = told(&mut ann, "pack-loot t:prize").await;
    assert!(
        !heard.contains(&message("loot minecraft:emerald")),
        "{heard:?}"
    );
    let heard = told(&mut ann, "recipe give Ann t:mine").await;
    let said = message("Unlocked 1 recipe(s) for Ann");
    assert!(heard.contains(&said), "{heard:?}");

    // A choice that cannot be made keeps the old content.
    let heard = told(&mut ann, "pack-only file/none").await;
    let said = message("not reloaded: there is no data pack `file/none`");
    assert!(heard.contains(&said), "{heard:?}");
    assert_eq!(off(), ["file/extra"]);

    let (marked, heard) = reloaded(&mut ann, "pack-only file/extra").await;
    assert!(marked && knows(&heard), "{heard:?}");
    assert!(off().is_empty());
    let heard = told(&mut ann, "pack-loot t:prize").await;
    assert!(
        heard.contains(&message("loot minecraft:emerald")),
        "{heard:?}"
    );
    instance.shutdown().await;
}

/// A pack that lets flowers stand on stone, which block behaviour reads.
fn soil(world: &Path) {
    pack_meta(world, "soil");
    let tag = r#"{"values": ["minecraft:stone"]}"#;
    put(
        world,
        "soil/data/minecraft/tags/block/supports_vegetation.json",
        tag,
    );
}

/// Whether a poppy that Ann puts on the ground at `x` stays there.
async fn plants(ann: &mut TestClient, x: i32, sequence: i32) -> bool {
    place(ann, "poppy", [x, 62, 2], sequence).await;
    seen(ann, 600).await;
    ann.block_at(x, 63, 2) == state("poppy")
}

#[tokio::test]
async fn block_behaviour_reads_the_block_tags_of_a_reload() {
    let (instance, mut ann, _folders) = started("pack-reload-behaviour", soil).await;
    assert!(plants(&mut ann, -1, 1).await);

    reloaded(&mut ann, "pack-none").await;
    assert!(!plants(&mut ann, 0, 2).await);

    reloaded(&mut ann, "pack-only file/soil").await;
    assert!(plants(&mut ann, 1, 3).await);
    instance.shutdown().await;
}
