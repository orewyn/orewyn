//! Setup for the tests of worlds and world copies.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test setup fails loudly; each test file uses some helpers"
)]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{ClientError, Joined, LoginOutcome, Other, Seen, TestClient};

use super::logs;
use super::movement::PATIENCE;

/// How long a test waits for something that needs a generated world. It only ends a hang: a
/// dev build does not optimise the generator (ADR i0555), and the other tests share the cores.
pub const GENERATED: Duration = Duration::from_mins(2);

/// Waits for the chunks around a player who joined a generated world with view distance 2.
pub async fn generated_chunks(client: &mut TestClient) {
    let got = client.wait_for_chunks(25, GENERATED).await.unwrap();
    assert!(got, "{:#?}", logs::lines());
}

/// Two persistent worlds; players join the lobby.
pub const TWO_WORLDS: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    gamemode = \"spectator\"\n\
    [worlds]\ndefault = \"orewyn:lobby\"\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\n\
    [worlds.\"orewyn:arena\"]\nspawn = [0.5, 100.0, 0.5]\n";

pub const WORLD_SCOPE: &str = "scope = \"world\"\nworlds = [\"orewyn:lobby\", \"orewyn:arena\"]";
pub const BOTH_WORLDS: &str = "worlds = [\"orewyn:lobby\", \"orewyn:arena\"]";

/// Logs in a player, finishes configuration and joins.
pub async fn join(instance: &Instance, name: &str) -> (TestClient, Joined) {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login(name, |_, _| {}).await.unwrap();
    assert!(
        matches!(outcome, LoginOutcome::Finished(_)),
        "{name} did not log in: {outcome:?}"
    );
    // `recipe_book` turns this back on through `Player::new`.
    client.recipe_book = false;
    client.configure(None).await.unwrap();
    let joined = client.join().await.unwrap();
    (client, joined)
}

/// The next thing the client sees. It waits for as long as a busy machine may take.
pub async fn next_seen(client: &mut TestClient) -> Seen {
    let seen = client.next_seen(PATIENCE).await.unwrap();
    seen.expect("the client sees something")
}

/// What `read` gathers of the client until `done` holds for all of it, or
/// [`PATIENCE`] runs out: a busy machine answers later than any fixed window.
pub async fn until<T>(
    client: &mut TestClient,
    mut read: impl AsyncFnMut(&mut TestClient, Duration) -> Result<Vec<T>, ClientError>,
    done: impl Fn(&[T]) -> bool,
) -> Vec<T> {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut got = Vec::new();
    while !done(&got) && tokio::time::Instant::now() < deadline {
        got.extend(read(client, Duration::from_millis(100)).await.unwrap());
    }
    got
}

/// What the client sees of others until `done` holds for all of it.
pub async fn others_until(client: &mut TestClient, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
    let read = async |c: &mut TestClient, time| c.others_for(time).await;
    until(client, read, done).await
}

/// What the client sees in the next `ms` milliseconds.
pub async fn seen(client: &mut TestClient, ms: u64) -> Vec<Seen> {
    let mut got = client.seen_for(Duration::from_millis(ms)).await.unwrap();
    // Every other player shows on the locator bar; `locator_bar` reads those itself.
    // Advancements and the recipes they reward follow from what a test gives a player or
    // does with it; the tests of those read them themselves.
    got.retain(|s| {
        !matches!(
            s,
            Seen::Waypoint(_) | Seen::Advancements { .. } | Seen::Book(_)
        )
    });
    got
}

pub fn message(text: &str) -> Seen {
    Seen::Message(text.to_owned())
}

pub fn respawn(dimension: &str, position: (f64, f64, f64)) -> Seen {
    Seen::Respawn {
        dimension: dimension.to_owned(),
        position,
        chunks_load_start: true,
    }
}

/// The ID of an entity type in the registry of the data generator.
pub fn entity_kind(name: &str) -> i32 {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/registries.json"
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let entries = &report["minecraft:entity_type"]["entries"];
    let id = &entries[format!("minecraft:{name}")]["protocol_id"];
    i32::try_from(id.as_i64().unwrap()).unwrap()
}
