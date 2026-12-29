//! `host:data-packs`, the value that a plugin gets for a function of a data pack
//! (ADR-0708), and the predicates, item modifiers and dialogs that it uses. Also
//! `host:structures/saved`, the structures that structure blocks saved.

use crate::common::clock::count_ticks;
use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, ShownDialog, TestClient};

use crate::common::answers::{seen_until, up_to_now};
use crate::common::building::{joined, place, providers};
use crate::common::folders::pack_meta;
use crate::common::lists::Lists;
use crate::common::plugins::{self, Dir};
use crate::common::worlds::message;
use crate::structure_blocks::{press, screen};
use orewyn::tools::testclient::protocol::generated::types::{StructureMode, StructureUpdateType};

mod command_ports;
mod game_tests;
mod reload;
mod written;

fn put(world: &Path, file: &str, text: &str) {
    let path = world.join("datapacks").join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// `base` below `over`, which both have the dialog `t:hi`.
fn packs(world: &Path) {
    for name in ["base", "over"] {
        pack_meta(world, name);
        put(world, &format!("{name}/data/t/dialog/hi.json"), name);
    }
    for (name, lines) in [
        ("value", "return 7"),
        ("other", "return 5"),
        ("macro", "$return $(n)"),
        ("quiet", "say quiet"),
        ("deep", "function t:value\nreturn 2"),
        ("outer", "pack-run function t:value"),
    ] {
        put(
            world,
            &format!("base/data/t/function/{name}.mcfunction"),
            lines,
        );
    }
    let tag = r#"{"values": ["t:value", "t:other"]}"#;
    put(world, "base/data/t/tags/function/both.json", tag);
}

/// An instance with the data packs that `fill` writes, and Ann in it as an operator. The
/// folders are removed when they are dropped, so the test holds them while it runs.
async fn started(name: &str, fill: fn(&Path)) -> (Instance, TestClient, (Dir, Lists)) {
    started_with("orewyn_test_data_packs", name, fill).await
}

/// [`started`] with the test plugin of `package`.
async fn started_with(
    package: &str,
    name: &str,
    fill: fn(&Path),
) -> (Instance, TestClient, (Dir, Lists)) {
    let dir = plugins::package_of(package);
    let world = dir.path.join("world");
    std::fs::create_dir_all(&world).unwrap();
    fill(&world);
    let lists = Lists::new(name);
    lists.write("ops.json", "[]");
    let path = world.display().to_string();
    let worlds = format!(
        "gamemode = \"creative\"\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
         storage = \"vanilla:anvil\"\npath = {path:?}\nspawn = [0.5, 63.0, 0.5]\n"
    );
    let config = plugins::config(&dir, &(lists.toml() + &worlds));
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat)
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    instance.command("op Ann");
    up_to_now(&instance, &mut ann).await;

    (instance, ann, (dir, lists))
}

#[tokio::test]
async fn a_plugin_reads_the_data_packs_and_what_their_functions_return() {
    let (instance, mut ann, _folders) = started("pack-plugin", packs).await;

    for (line, told) in [
        ("pack-run function t:value", "ran 7"),
        ("pack-run function #t:both", "ran 12"),
        ("pack-run function t:macro {n: 41}", "ran 41"),
        // No function of the line returns a value.
        ("pack-run function t:quiet", "ran 1"),
        // What a function calls does not count for the line.
        ("pack-run function t:deep", "ran 2"),
        ("pack-run function t:none", "ran 0"),
        // A line that runs while a function does is answered when its own call ended.
        ("function t:outer", "ran 7"),
        ("pack-list data/t", "list dialog/ function/ tags/"),
        ("pack-read data/t/dialog/hi.json", "read over of base,over"),
        ("pack-read data/t/dialog/no.json", "read none of "),
    ] {
        ann.command(line).await.unwrap();
        let told = message(told);
        seen_until(&mut ann, |heard| heard.contains(&told)).await;
    }
    instance.shutdown().await;
}

/// A pack with a predicate on the block underfoot, an item modifier and dialogs that lead
/// back to each other, one of them a list of a tag.
fn used(world: &Path) {
    pack_meta(world, "used");
    let below = |block: &str| {
        format!(
            r#"{{"type": "minecraft:location_check", "offsetY": -1,
                "predicate": {{"block": {{"blocks": "minecraft:{block}"}}}}}}"#
        )
    };
    let file = |path: &str, text: &str| put(world, &format!("used/data/t/{path}.json"), text);
    file("predicate/on_stone", &below("stone"));
    file("predicate/on_dirt", &below("dirt"));
    file(
        "item_modifier/five",
        r#"{"type": "minecraft:set_count", "count": 5}"#,
    );
    file(
        "dialog/first",
        r#"{"type": "minecraft:notice", "title": "First", "action": {"label": "Next",
            "action": {"type": "show_dialog", "dialog": "t:second"}}}"#,
    );
    file(
        "dialog/second",
        r##"{"type": "minecraft:dialog_list", "title": "Second", "dialogs": "#t:menu",
            "exit_action": {"label": "Back",
                "action": {"type": "show_dialog", "dialog": "t:first"}}}"##,
    );
    file(
        "dialog/entry",
        r#"{"type": "minecraft:notice", "title": "Entry"}"#,
    );
    file("tags/dialog/menu", r#"{"values": ["t:entry"]}"#);
    file(
        "dialog/round",
        r#"{"type": "minecraft:dialog_list", "title": "Round", "dialogs": "t:round"}"#,
    );
}

/// The dialog that the client is shown next.
async fn dialog(client: &mut TestClient) -> ShownDialog {
    let is_dialog = |s: &Seen| matches!(s, Seen::Dialog(_));
    let heard = seen_until(client, |got| got.iter().any(is_dialog)).await;
    let shown = heard.iter().find_map(|s| match s {
        Seen::Dialog(d) => Some(d.clone()),
        _ => None,
    });
    shown.unwrap_or_else(|| panic!("{heard:?}"))
}

#[tokio::test]
async fn a_plugin_uses_the_predicates_item_modifiers_and_dialogs_of_the_packs() {
    let (instance, mut ann, _folders) = started("pack-plugin-uses", used).await;

    for (line, told) in [
        ("pack-test t:on_stone", "predicate true"),
        ("pack-test t:on_dirt", "predicate false"),
        ("pack-test t:none", "t:none: unknown predicate `t:none`"),
        ("pack-modify t:five", "minecraft:stick x5"),
        ("pack-dialog t:none", "there is no dialog `t:none`"),
        (
            "pack-dialog t:round",
            "the dialog `t:round`: it leads back to itself",
        ),
    ] {
        ann.command(line).await.unwrap();
        let told = message(told);
        seen_until(&mut ann, |heard| heard.contains(&told)).await;
    }

    ann.command("pack-dialog t:first").await.unwrap();
    let first = dialog(&mut ann).await;
    assert_eq!(first.title, "First");
    ann.click_dialog(0, &[]).await.unwrap();
    let second = dialog(&mut ann).await;
    let entries: Vec<_> = second.dialogs.iter().map(|d| d.title.as_str()).collect();
    assert_eq!((second.title.as_str(), entries), ("Second", vec!["Entry"]));
    ann.click_dialog(0, &[]).await.unwrap();
    assert_eq!(dialog(&mut ann).await, first);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_what_a_structure_block_saved() {
    let (instance, mut ann, _folders) = started("pack-plugin-saved", |_| {}).await;
    place(&mut ann, "structure_block", [1, 62, 2], 1).await;
    let placed = |s: &Seen| matches!(s, Seen::BlockAck(n) if *n >= 1);
    seen_until(&mut ann, |got| got.iter().any(placed)).await;
    let save = screen(StructureMode::Save, "acme:house", [3, 1, 2]);
    press(&mut ann, StructureUpdateType::SaveArea, &save).await;

    for (line, told) in [
        ("pack-saved acme:house", "saved 3x1x2"),
        ("pack-saved acme:none", "saved none"),
        ("pack-saved ..:house", "saved none"),
    ] {
        ann.command(line).await.unwrap();
        let told = message(told);
        seen_until(&mut ann, |heard| heard.contains(&told)).await;
    }
    instance.shutdown().await;
}
