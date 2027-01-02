//! `host:nbt`: a plugin reads, merges and removes a path of the data of an entity, a player
//! and a command storage (ADR-0727).

mod away;
mod falls;
mod placed;
mod shown;

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use crate::common::scene;
use orewyn::tools::testclient::auth::offline_uuid;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{joined, providers};
use crate::common::inventory::Player;
use crate::common::plugins;
use crate::common::rcon::Rcon;

fn config(dir: &plugins::Dir, world: &Path, more: &str) -> orewyn::config::Config {
    let path = world.display().to_string();
    // The test makes an operator, and the default file would land in the checkout.
    let ops = world.with_file_name("ops.json");
    let ann = offline_uuid("Ann");
    let list = format!(r#"[{{"uuid":"{ann}","name":"Ann","level":4}}]"#);
    std::fs::write(&ops, list).unwrap();
    let ops = ops.display().to_string();
    let extra = format!(
        "ops-file = {ops:?}\ngamemode = \"creative\"\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
         storage = \"vanilla:anvil\"\npath = {path:?}\nspawn = [0.5, 63.0, 0.5]\n{more}"
    );
    plugins::config(dir, &extra)
}

async fn start(dir: &plugins::Dir, world: &Path) -> Instance {
    let flat = providers("stone");
    let config = config(dir, world, "");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat);
    instance.await.inspect(count_ticks).unwrap()
}

/// Runs the read `line` until `ann` is told `wanted`: a change shows from the tick after it.
async fn read(ann: &mut TestClient, line: &str, wanted: &str) {
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        ann.command(line).await.unwrap();
        let seen = ann.seen_in(Duration::from_millis(300)).await.unwrap();
        let told: Vec<_> = seen
            .iter()
            .filter_map(|s| match s {
                Seen::Message(m) => Some(m.as_str()),
                _ => None,
            })
            .collect();
        if told.contains(&wanted) {
            return;
        }
        assert!(clock::now() < deadline, "{wanted}: {told:?}");
    }
}

#[tokio::test]
async fn a_plugin_reads_merges_and_removes_the_data_of_an_entity_a_player_and_a_storage() {
    let dir = scene::add(plugins::package_of("orewyn_test_nbt_data"));
    let world = dir.path.join("world");
    let instance = start(&dir, &world).await;
    let mut ann = joined(&instance, "Ann").await;

    // An entity.
    scene::summon(&instance, "cow", [3.5, 63.0, 0.5], "");
    read(
        &mut ann,
        "nbt-get @e[type=cow] Pos[0]",
        "Pos[0]: [Double(3.5)]",
    )
    .await;
    ann.command("nbt-merge @e[type=cow] {Health:5f,note:'kept'}")
        .await
        .unwrap();
    read(
        &mut ann,
        "nbt-get @e[type=cow] Health",
        "Health: [Float(5.0)]",
    )
    .await;
    read(
        &mut ann,
        "nbt-get @e[type=cow] note",
        r#"note: [String("kept")]"#,
    )
    .await;
    ann.command("nbt-set @e[type=cow] Pos[0] 8.5d")
        .await
        .unwrap();
    read(
        &mut ann,
        "nbt-get @e[type=cow] Pos[0]",
        "Pos[0]: [Double(8.5)]",
    )
    .await;
    ann.command("nbt-remove @e[type=cow] note").await.unwrap();
    read(&mut ann, "nbt-get @e[type=cow] note", "note: []").await;

    // A player.
    ann.command("nbt-merge Ann {Health:7f,mine:{a:1,b:2}}")
        .await
        .unwrap();
    read(&mut ann, "nbt-get Ann Health", "Health: [Float(7.0)]").await;
    read(&mut ann, "nbt-get Ann mine.a", "mine.a: [Int(1)]").await;
    ann.command("nbt-remove Ann mine.a").await.unwrap();
    read(&mut ann, "nbt-get Ann mine.a", "mine.a: []").await;
    ann.command("nbt-set Ann Inventory [{Slot:0b,id:'minecraft:stone',count:3}]")
        .await
        .unwrap();
    let id = r#"Inventory[0].id: [String("minecraft:stone")]"#;
    read(&mut ann, "nbt-get Ann Inventory[0].id", id).await;

    // A command storage.
    ann.command("nbt-box-merge {round:3,old:true}")
        .await
        .unwrap();
    read(&mut ann, "nbt-box-get round", "round: [Int(3)]").await;
    ann.command("nbt-box-remove old").await.unwrap();
    read(&mut ann, "nbt-box-get old", "old: []").await;
    drop(ann);
    instance.shutdown().await;

    // The storage is saved with the default world.
    assert!(world.join("data/test/command_storage.dat").exists());
    let instance = start(&dir, &world).await;
    let mut ann = joined(&instance, "Ann").await;
    read(&mut ann, "nbt-box-get round", "round: [Int(3)]").await;
    read(&mut ann, "nbt-get Ann mine.b", "mine.b: [Int(2)]").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_uses_paths_on_a_compound_that_it_holds() {
    let dir = scene::add(plugins::package_of("orewyn_test_nbt_data"));
    let world = dir.path.join("world");
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let config = config(&dir, &world, rcon);
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat)
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());

    for (line, told) in [
        ("tag-new {list:[1,3],deep:{a:1b}}", ""),
        ("tag-insert list 1 2", "changed 1"),
        ("tag-insert list -1 4", "changed 1"),
        ("tag-get list[]", "[Int(1), Int(2), Int(3), Int(4)]"),
        ("tag-insert list 9 5", "BadIndex"),
        ("tag-insert deep 0 5", "NotList"),
        ("tag-merge deep {b:2b}", "changed 1"),
        ("tag-merge deep {b:2b}", "changed 0"),
        ("tag-merge list {b:2b}", "NotCompound"),
        ("tag-set list[0] 7", "changed 1"),
        ("tag-remove list[{}]", "changed 0"),
        ("tag-remove list", "changed 1"),
        ("tag-set none[0].a 1", "NothingFound"),
        ("tag-get list", "[]"),
        ("tag-show", "{deep: {a: 1b, b: 2b}}"),
        ("tag-deep", "true true"),
    ] {
        assert_eq!(admin.run(line).await, told, "{line}");
    }
    instance.shutdown().await;
}

/// Puts a written book on the lectern at `x`, which fills it in, and returns what `ann`
/// sees on opening it.
async fn lectern_book(instance: &Instance, ann: &mut Player, x: i32) -> String {
    let page = |storage| format!(r#"{{nbt:"a",storage:"{storage}",plain:true,extra:["?"]}}"#);
    let pages = [page("test:box"), page("test:none")].join(",");
    let content = format!(r#"{{title:"a",author:"b",pages:[{pages}]}}"#);
    let components = format!(r#"{{"minecraft:written_book_content":{content}}}"#);
    let book = format!(r#"{{id:"minecraft:written_book",count:1,components:{components}}}"#);
    let lectern = format!("lectern[has_book=true]{{Book:{book}}}");
    scene::block(instance, [x, 63, 2], &lectern);
    ann.wait(600).await;
    ann.use_on([x, 63, 2]).await;
    ann.until(|a| a.open.is_some()).await;
    let shown = format!("{:?}", ann.screen().components);
    ann.close().await;
    shown
}

#[tokio::test]
async fn a_written_book_shows_what_a_command_storage_holds() {
    let dir = scene::add(plugins::package_of("orewyn_test_nbt_data"));
    let world = dir.path.join("world");
    let instance = start(&dir, &world).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client
        .command("nbt-box-merge {a:'stored-value'}")
        .await
        .unwrap();
    read(
        &mut ann.client,
        "nbt-box-get a",
        r#"a: [String("stored-value")]"#,
    )
    .await;
    let shown = lectern_book(&instance, &mut ann, 1).await;
    assert!(shown.contains("stored-value"), "{shown}");
    assert!(!shown.contains("storage"), "{shown}");
    drop(ann);
    instance.shutdown().await;

    // A book also reads a storage that is only on disk so far.
    let instance = start(&dir, &world).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let shown = lectern_book(&instance, &mut ann, -1).await;
    assert!(shown.contains("stored-value"), "{shown}");
    instance.shutdown().await;
}

#[tokio::test]
async fn rcon_gets_the_answer_of_a_command_that_reads_data() {
    let dir = scene::add(plugins::package_of("orewyn_test_nbt_data"));
    let world = dir.path.join("world");
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let config = config(&dir, &world, rcon);
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat)
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());

    assert_eq!(admin.run("nbt-box-merge {a:1}").await, "");
    // The answer is said in the tick that reads the data, after the command's own.
    assert_eq!(admin.run("nbt-box-get a").await, "a: [Int(1)]");
    // A command that never ends is answered after its 100 ticks.
    assert_eq!(
        admin.run("nbt-forget").await,
        "forgotten\nThe plugin of the command did not finish it in time"
    );
    instance.shutdown().await;
}
