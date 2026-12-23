//! Setup for the tests of the example lobby: the island world and its package.

#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "test setup fails loudly; each test file uses some helpers"
)]

use orewyn::Instance;
use orewyn_testclient::{Seen, TestClient};
use orewyn_world::BlockRegistry;

use super::worlds::{join, seen};
use super::{plugins, reload};

/// The lobby world is the steampunk island; players join it.
const WORLDS: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 8000\n\
    [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 4\n\
    [worlds.\"orewyn:lobby\"]\ngenerator = \"example:lobby\"\n\
    lighting = \"vanilla:lighting\"\n\
    physics = \"vanilla:physics\"\ngame-mode = \"adventure\"\nspawn = [0.5, 101.0, 0.5]\n";

pub async fn start() -> (plugins::Dir, Instance) {
    start_with("", "").await
}

/// Like [`start`], with more settings for `example:matches` and more config tables.
pub async fn start_with(matches: &str, tables: &str) -> (plugins::Dir, Instance) {
    let both = "worlds = [\"orewyn:lobby\", \"example:match-*\"]";
    let dir = plugins::example_of("orewyn_example_lobby")
        .set("example:lobby", &format!("scope = \"world\"\n{both}"))
        .set("example:matches", both)
        .settings("example:matches", matches);
    let instance = plugins::start(&dir, &format!("{WORLDS}{tables}")).await;
    (dir, instance)
}

/// A void lobby world with no `generator`, as in `examples/void`.
pub async fn start_without_island() -> (plugins::Dir, Instance) {
    let worlds = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 8000\n\
        [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 4\n\
        [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\n";
    let dir = plugins::example_of("orewyn_example_lobby").set("example:lobby", "scope = \"world\"");
    let instance = plugins::start(&dir, worlds).await;
    (dir, instance)
}

/// The island world with no `[plugins.*]` table: the lobby is one copy for the instance.
pub async fn start_with_no_plugin_settings() -> (plugins::Dir, Instance) {
    let dir = plugins::example_of("orewyn_example_lobby");
    let instance = plugins::start(&dir, WORLDS).await;
    (dir, instance)
}

/// The island world in an instance that reloads changed packages.
pub async fn start_reloading() -> reload::Running {
    let dir = plugins::example_of("orewyn_example_lobby").set("example:lobby", "scope = \"world\"");
    // `WORLDS` opens with top-level keys, so the reload table goes after it.
    reload::start(dir, &format!("{WORLDS}{}", reload::FAST)).await
}

/// Writes the lobby package again with an empty custom section at its end: new bytes, so the
/// instance reloads it.
pub fn touch_package(running: &reload::Running) {
    let path = running.dir.path.join("orewyn_example_lobby.wasm");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.extend_from_slice(&[0, 2, 1, b'x']);
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).unwrap();
    std::fs::rename(&tmp, &path).unwrap();
}

/// The island world seen eight chunks far, which takes in the whole mountain.
pub async fn start_far() -> (plugins::Dir, TestClient, Instance) {
    let far = WORLDS.replace("view-distance = 4", "view-distance = 8");
    let dir = plugins::example_of("orewyn_example_lobby").set("example:lobby", "scope = \"world\"");
    let instance = plugins::start(&dir, &far).await;
    let (mut client, _) = join(&instance, "Ann").await;
    for _ in 0..120 {
        seen(&mut client, 500).await;
        if client.chunk_positions().len() >= 17 * 17 {
            break;
        }
    }
    let loaded = client.chunk_positions().len();
    assert_eq!(loaded, 17 * 17, "not every chunk arrived");
    (dir, client, instance)
}

/// The lit blocks of the departure clock at the airship dock.
pub fn lit_on_clock(client: &TestClient, registry: &BlockRegistry) -> usize {
    (105..=112)
        .flat_map(|y| (-7..=8).map(move |z| [-29, y, z]))
        .filter(|[x, y, z]| {
            let state = client.block_at(*x, *y, *z).unwrap_or(0);
            registry.block_name(state) == Some("minecraft:sea_lantern")
        })
        .count()
}

/// The lit blocks of the greeting on the billboard south of the island.
pub fn greeting(client: &TestClient, registry: &BlockRegistry) -> Vec<[i32; 3]> {
    (108..=115)
        .flat_map(|y| (-27..=26).map(move |x| [x, y, 46]))
        .filter(|[x, y, z]| {
            let state = client.block_at(*x, *y, *z).unwrap_or(0);
            !matches!(registry.block_name(state), Some("minecraft:air") | None)
        })
        .collect()
}

/// Joins and waits until the island around the spawn has arrived.
pub async fn arrive(instance: &Instance, name: &str) -> (TestClient, Vec<Seen>) {
    let (mut client, _) = join(instance, name).await;
    let mut got = Vec::new();
    for _ in 0..30 {
        got.extend(seen(&mut client, 500).await);
        if client.chunk_positions().len() >= 81 {
            break;
        }
    }
    (client, got)
}
