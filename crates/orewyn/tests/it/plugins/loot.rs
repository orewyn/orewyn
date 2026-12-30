//! `host:loot`: a plugin changes loot tables in `orewyn:loot/load`, and a client is told what
//! a roll gives. It also drops what it rolls with a tool and for a mob, and computes number
//! providers.

use crate::common;
use crate::pack_content::put;

use common::answers;
use common::building::{joined, start_plugins, world};
use common::folders::pack_meta;
use common::plugins;
use common::reload;
use common::worlds::{join, nothing_for, seen_until, until};
use orewyn::tools::testclient::{Seen, TestClient};

const EDITOR: &str = "test:loot";

/// What a player sees: the three tables, then the refusal of the wrong edit.
fn assert_tells(got: &[Seen], tables: [&str; 3]) {
    let texts: Vec<String> = got
        .iter()
        .map(|s| match s {
            Seen::Message(text) => text.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(texts.get(..3).unwrap_or_default(), tables, "{texts:?}");
    assert_eq!(texts.len(), 4, "{texts:?}");
    assert!(texts[3].contains("unknown item"), "{texts:?}");
}

/// What a player is told when it joins: [`assert_tells`] of all up to the refusal.
async fn tells(client: &mut TestClient, tables: [&str; 3]) {
    let last = |s: &Seen| matches!(s, Seen::Message(text) if text.contains("unknown item"));
    let got = seen_until(client, |_, got| got.iter().any(last)).await;
    assert_tells(&got, tables);
    nothing_for(client, 500, |_| true).await;
}

const CHANGED: [&str; 3] = [
    "minecraft:blocks/dirt: minecraft:dirt x1, minecraft:diamond x1",
    "test:gift: minecraft:stick x1",
    "minecraft:blocks/sand: minecraft:glass x1",
];

const VANILLA: [&str; 3] = [
    "minecraft:blocks/dirt: minecraft:dirt x1",
    "there is no loot table `test:gift`",
    "minecraft:blocks/sand: minecraft:sand x1",
];

#[tokio::test]
async fn a_plugin_changes_tables_and_its_removal_undoes_them() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_loot");
    let extra = format!(
        "keep-alive-interval-ms = 100\ngamemode = \"spectator\"\n{}",
        reload::FAST
    );
    let mut running = reload::start(dir, &extra).await;
    let (mut ann, _) = join(&running.instance, "Ann").await;
    tells(&mut ann, CHANGED).await;

    // Turned off, the editor's edits go.
    let from = common::logs::lines().len();
    running.dir.toggles.push((EDITOR.to_owned(), false));
    running.save_config();
    assert!(running.reload_applied(from, EDITOR).await);
    let (mut bob, _) = join(&running.instance, "Bob").await;
    tells(&mut bob, VANILLA).await;

    // Turned on again, it is asked for its edits again.
    let from = common::logs::lines().len();
    running.dir.toggles.push((EDITOR.to_owned(), true));
    running.save_config();
    assert!(running.reload_applied(from, EDITOR).await);
    let (mut cara, _) = join(&running.instance, "Cara").await;
    tells(&mut cara, CHANGED).await;
    running.shutdown().await;
}

/// Runs `command` and returns the messages that answer it.
async fn answer(player: &mut TestClient, command: &str) -> String {
    player.command(command).await.unwrap();
    let said = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Message(_)));
    format!("{:?}", answers::seen_until(player, said).await)
}

#[tokio::test]
async fn a_plugin_drops_what_a_block_gives_to_a_tool_and_what_a_mob_gives() {
    let dir = plugins::package_of("orewyn_test_loot");
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;

    let said = answer(&mut ann, "droploot").await;
    assert!(said.contains("dropped"), "{said}");
    let loose = answer(&mut ann, "dropped").await;
    // The shears keep the cobweb whole and the fire cooks the beef.
    for item in [
        "minecraft:coal",
        "minecraft:cobweb",
        "minecraft:cooked_beef",
    ] {
        assert!(loose.contains(item), "{item}: {loose}");
    }
    assert!(!loose.contains("minecraft:string"), "{loose}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_computes_the_providers_of_vanilla_a_pack_and_its_own() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("world");
    pack_meta(&path, "p");
    let seven = r#"{"type": "minecraft:add", "inputs": [3, 4]}"#;
    put(&path, "t/context_int_provider/seven.json", seven);
    let dir = plugins::package_of("orewyn_test_loot");
    let instance = start_plugins(&dir, &world("creative", 0.5, Some(&path))).await;
    let mut ann = joined(&instance, "Ann").await;

    let said = answer(&mut ann, "computed").await;
    // The default context, a blast furnace and a pig.
    let want = "1600 1 7 0, 800 2 7 0, 1600 1 7 1, the number cannot be computed";
    assert!(said.contains(want), "{said}");
    instance.shutdown().await;
}

/// Runs `command` and returns the message with `marker` that answers it.
async fn said(player: &mut TestClient, command: &str, marker: &str) -> String {
    player.command(command).await.unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let holds = |s: &Seen| matches!(s, Seen::Message(text) if text.contains(marker));
    let got = until(player, read, |got| got.iter().any(holds)).await;
    let found = got.into_iter().find(holds);
    format!("{found:?}")
}

/// What `read` answers in a new flat world: the stored number, the sky light level of the
/// first ticks of a day and the 96 blocks of water fog in plains.
fn assert_reads(said: &str, stored: &str) {
    let words: Vec<&str> = said.split(['"', ' ']).collect();
    let read = words.iter().position(|w| *w == "read").expect(said);
    assert_eq!(words.get(read + 1), Some(&stored), "{said}");
    let light: f32 = words[read + 2].parse().unwrap();
    assert!(light > 14.0 && light < 15.0, "{said}");
    assert_eq!(&words[read + 3..read + 5], ["96", "96"], "{said}");
}

#[tokio::test]
async fn a_plugin_computes_what_command_storage_and_the_world_hold() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("world");
    pack_meta(&path, "p");
    // A pack cannot replace a biome of vanilla, so its attributes are not read either.
    let plains = r#"{"attributes": {"minecraft:visual/water_fog_end_distance": 5.0}}"#;
    put(&path, "minecraft/worldgen/biome/plains.json", plains);
    let dir = plugins::package_of("orewyn_test_loot");
    let instance = start_plugins(&dir, &world("creative", 0.5, Some(&path))).await;
    let mut ann = joined(&instance, "Ann").await;

    // Nothing is stored yet, so the fallback answers.
    assert_reads(&said(&mut ann, "read", "read").await, "-1");
    said(&mut ann, "keep", "kept").await;
    assert_reads(&said(&mut ann, "read", "read").await, "41");
    instance.shutdown().await;
}
