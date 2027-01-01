//! Saved worlds of plugins: what a client sees after a restart, a copy, an unload and a delete.

use crate::common;
use crate::common::clock;
use common::answers::heard;

use std::path::Path;
use std::time::Duration;

use common::lists::Lists;
use common::plugins;
use common::templates::expect;
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

async fn start(folder: &Path) -> (Instance, TestClient) {
    let dir = common::scene::add(plugins::package_of("orewyn_test_saved_worlds"));
    // An operator, so that many commands are not chat spam.
    let lists = Lists::new("saved-worlds");
    let worlds = format!(
        "{}[worlds]\nview-distance = 2\nsaved-folder = '{}'\nmax-saved = 2\n\
         [worlds.\"orewyn:lobby\"]\n",
        lists.toml(),
        folder.display()
    );
    let instance = plugins::start(&dir, &worlds).await;
    let (client, _) = join(&instance, "Ann").await;
    (instance, client)
}

/// Runs a command and waits for an answer that holds `answer`.
pub(crate) async fn run(client: &mut TestClient, line: &str, answer: &str) {
    client.command(line).await.unwrap();
    let until = clock::now() + Duration::from_secs(20);
    loop {
        match client.next_seen(Duration::from_millis(500)).await.unwrap() {
            Some(Seen::Message(m)) if m.contains(answer) => return,
            seen => assert!(
                clock::now() < until,
                "`{line}` did not answer `{answer}`, last {seen:?}: {:#?}",
                common::logs::lines()
            ),
        }
    }
}

const GOLD: &str = "minecraft:gold_block";
const AIR: &str = "minecraft:air";
const VILLAGERS: &str = "execute as @e[type=villager] run say moo";

/// Goes to `world`, waits for its chunk, and writes gold at `x 70 1` there.
pub(crate) async fn write_gold(client: &mut TestClient, world: &str, x: i32) {
    run(client, &format!("sw go {world}"), "done").await;
    expect(client, [x, 70, 1], AIR).await;
    run(client, &format!("sw gold {world} {x}"), "done").await;
    expect(client, [x, 70, 1], GOLD).await;
}

#[tokio::test]
async fn a_saved_world_is_there_after_a_restart() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let (instance, mut ann) = start(tmp.path()).await;
    run(&mut ann, "sw create test:a", "done").await;
    write_gold(&mut ann, "test:a", 1).await;
    // A mob that stays on the gold, which is saved with its chunk when the world unloads.
    common::scene::summon(
        &common::scene::In(&instance, "test:a"),
        "villager",
        [1.5, 71.0, 1.5],
        "",
    );
    // The console runs in order, so this comes after the villager.
    common::scene::tell(&instance, "Ann", "summoned");
    heard(&mut ann, "summoned").await;
    run(&mut ann, VILLAGERS, "moo").await;
    run(&mut ann, "sw note test:a 7", "done").await;
    // The values of a world are written when it unloads, and go with a copy.
    run(&mut ann, "sw go orewyn:lobby", "done").await;
    run(&mut ann, "sw unload test:a", "done").await;
    run(&mut ann, "sw load test:a", "done").await;
    run(&mut ann, "sw read test:a", "note: 7").await;
    run(&mut ann, "sw go test:a", "done").await;
    expect(&mut ann, [1, 70, 1], GOLD).await;
    run(&mut ann, VILLAGERS, "moo").await;
    run(&mut ann, "sw note test:a 8", "done").await;
    run(&mut ann, "sw copy test:a test:b", "done").await;
    instance.shutdown().await;

    let (instance, mut ann) = start(tmp.path()).await;
    run(&mut ann, "sw list", "saved: [test:a test:b]").await;
    run(&mut ann, "sw load test:a", "done").await;
    run(&mut ann, "sw go test:a", "done").await;
    expect(&mut ann, [1, 70, 1], GOLD).await;
    run(&mut ann, "sw read test:a", "note: 8").await;
    run(&mut ann, VILLAGERS, "moo").await;
    run(&mut ann, "sw load test:b", "done").await;
    run(&mut ann, "sw read test:b", "note: 8").await;
    instance.shutdown().await;
}

/// An unload moves its players out and drops the chunks in one tick. They are sent again on the
/// way back, also when no other world has chunks.
#[tokio::test]
async fn a_reloaded_world_is_sent_again_to_a_player_who_left_it() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let (instance, mut ann) = start(tmp.path()).await;
    run(&mut ann, "sw create test:a", "done").await;
    write_gold(&mut ann, "test:a", 1).await;
    expect(&mut ann, [1, 70, 1], GOLD).await;
    run(&mut ann, "sw unload test:a", "done").await;
    run(&mut ann, "sw load test:a", "done").await;
    run(&mut ann, "sw go test:a", "done").await;
    expect(&mut ann, [1, 70, 1], GOLD).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn copies_change_alone_and_a_delete_removes_one() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let (instance, mut ann) = start(tmp.path()).await;
    run(&mut ann, "sw create test:a", "done").await;
    write_gold(&mut ann, "test:a", 1).await;
    run(&mut ann, "sw copy test:a test:b", "done").await;
    run(&mut ann, "sw load test:b", "done").await;
    write_gold(&mut ann, "test:b", 2).await;
    expect(&mut ann, [1, 70, 1], GOLD).await;
    expect(&mut ann, [2, 70, 1], GOLD).await;
    run(&mut ann, "sw go test:a", "done").await;
    expect(&mut ann, [1, 70, 1], GOLD).await;
    expect(&mut ann, [2, 70, 1], AIR).await;

    // What a world holds is written when it unloads.
    run(&mut ann, "sw unload test:b", "done").await;
    run(&mut ann, "sw load test:b", "done").await;
    run(&mut ann, "sw go test:b", "done").await;
    expect(&mut ann, [2, 70, 1], GOLD).await;

    run(&mut ann, "sw create test:c", "max-saved").await;
    run(&mut ann, "sw delete orewyn:lobby", "no saved world").await;

    // The player is in the world that goes.
    run(&mut ann, "sw delete test:b", "done").await;
    run(&mut ann, "sw list", "saved: [test:a]").await;
    run(&mut ann, "sw load test:b", "no saved world").await;
    assert!(!tmp.path().join("test/b").exists());
    assert!(tmp.path().join("test/a").exists());
    instance.shutdown().await;
}
