//! Setup for the tests of the example lobby: the island world and its package.

#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "test setup fails loudly; each test file uses some helpers"
)]

use loam_server::Instance;
use loam_testclient::{Seen, TestClient};

use super::plugins;
use super::worlds::{join, seen};

/// The lobby world is the steampunk island; players join it.
const WORLDS: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 8000\n\
    [worlds]\ndefault = \"loam:lobby\"\nview-distance = 4\n\
    [worlds.\"loam:lobby\"]\ngenerator = \"example:lobby-island\"\n\
    lighting = \"vanilla:lighting\"\n\
    physics = \"vanilla:physics\"\ngame-mode = \"adventure\"\nspawn = [0.5, 101.0, 0.5]\n";

pub async fn start() -> (plugins::Dir, Instance) {
    start_with("", "").await
}

/// Like [`start`], with more settings for `example:matches` and more config tables.
pub async fn start_with(matches: &str, tables: &str) -> (plugins::Dir, Instance) {
    let both = "worlds = [\"loam:lobby\", \"example:match-*\"]";
    let dir = plugins::example_of("loam_example_lobby")
        .set("example:lobby", &format!("scope = \"world\"\n{both}"))
        .set("example:matches", &format!("{both}\n{matches}"));
    let instance = plugins::start(&dir, &format!("{WORLDS}{tables}")).await;
    (dir, instance)
}

/// A void lobby world with no `generator`, as in `examples/void`.
pub async fn start_without_island() -> (plugins::Dir, Instance) {
    let worlds = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 8000\n\
        [worlds]\ndefault = \"loam:lobby\"\nview-distance = 4\n\
        [worlds.\"loam:lobby\"]\nspawn = [0.5, 64.0, 0.5]\n";
    let dir = plugins::example_of("loam_example_lobby").set("example:lobby", "scope = \"world\"");
    let instance = plugins::start(&dir, worlds).await;
    (dir, instance)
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
