//! `host:data-packs/manage`: a plugin switches a pack off and on while a player is online.

use crate::common::scene;
use std::path::Path;

use orewyn::storage::anvil::WorldFolder;
use orewyn::tools::testclient::{BookSeen, Seen, TestClient};

use crate::common::answers::{answered, seen_until};
use crate::common::building::{item, place, state};
use crate::common::folders::pack_meta;
use crate::common::worlds::{message, stays, until};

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

/// Runs `line` and returns all that the client is told until `done` holds for it, and
/// what was on its way by then: the refusal of a command that does not exist comes after it.
async fn told(client: &mut TestClient, line: &str, done: impl Fn(&[Seen]) -> bool) -> Vec<Seen> {
    client.command(line).await.unwrap();
    let mut heard = all_until(client, &done).await;
    assert!(done(&heard), "{line}: {heard:?}");
    client.command("end-of-told").await.unwrap();
    let over = |got: &[Seen]| {
        let mark = |s: &Seen| matches!(s, Seen::Message(m) if m.ends_with("end-of-told"));
        got.iter().any(mark)
    };
    let rest = all_until(client, over).await;
    assert!(over(&rest), "{line}: {rest:?}");
    heard.extend(rest);
    heard
}

/// Like `seen_until`, with the book and the advancements, which `seen` leaves out.
async fn all_until(client: &mut TestClient, done: impl Fn(&[Seen]) -> bool) -> Vec<Seen> {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    until(client, read, done).await
}

/// Whether the client was told `text`.
fn says(text: &str) -> impl Fn(&[Seen]) -> bool {
    let wanted = message(text);
    move |heard| heard.contains(&wanted)
}

/// What the client sees of the tags that a reload sends, once the plugin is answered.
async fn reloaded(client: &mut TestClient, line: &str) -> (bool, Vec<Seen>) {
    // The packs are read beside the ticks, which takes a while in a debug build.
    let heard = told(client, line, says("reloaded")).await;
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

    scene::recipe(&instance, "Ann", "give", "t:thing");
    let heard = all_until(&mut ann, knows).await;
    assert!(knows(&heard), "{heard:?}");
    told(&mut ann, "pack-grant t:won", toasts).await;
    let prize = says("loot minecraft:emerald");
    told(&mut ann, "pack-loot t:prize", &prize).await;
    // A recipe of a plugin, which a reload keeps.
    told(&mut ann, "pack-recipe", says("added")).await;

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
        told(&mut ann, line, says(said)).await;
    }
    let answer = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Message(_)));
    let heard = told(&mut ann, "pack-loot t:prize", answer).await;
    assert!(
        !heard.contains(&message("loot minecraft:emerald")),
        "{heard:?}"
    );
    let unlocked = says("Unlocked 1 recipe(s) for Ann");
    told(&mut ann, "recipe give Ann t:mine", unlocked).await;

    // A choice that cannot be made keeps the old content.
    let kept = says("not reloaded: there is no data pack `file/none`");
    told(&mut ann, "pack-only file/none", kept).await;
    assert_eq!(off(), ["file/extra"]);

    let (marked, heard) = reloaded(&mut ann, "pack-only file/extra").await;
    assert!(marked && knows(&heard), "{heard:?}");
    assert!(off().is_empty());
    told(&mut ann, "pack-loot t:prize", &prize).await;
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
    let handled = |s: &Seen| matches!(s, Seen::BlockAck(n) if *n >= sequence);
    seen_until(ann, |got| got.iter().any(handled)).await;
    answered(ann, "pack-packs").await;
    let planted = |c: &TestClient| c.block_at(x, 63, 2) == state("poppy");
    let there = planted(ann);
    if there {
        // And it does not break off right after.
        stays(ann, 600, planted).await;
    }
    there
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
