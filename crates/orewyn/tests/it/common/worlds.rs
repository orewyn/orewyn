//! Setup for the tests of worlds.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{
    ClientError, Fought, Joined, LoginOutcome, Other, Seen, TestClient,
};

use super::clock::InGame;
use super::movement::PATIENCE;
use super::{clock, logs};

/// How long a test waits for something that needs a generated world. It only ends a hang: a
/// dev build does not optimise the generator (ADR-0387), and the other tests share the cores.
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

/// Reads until the client holds the square of chunks of `view`.
pub async fn holds(client: &mut TestClient, view: usize) {
    let wanted = (2 * view + 1).pow(2);
    let deadline = clock::now() + Duration::from_secs(30);
    while client.chunk_positions().len() != wanted {
        assert!(
            clock::now() < deadline,
            "{} chunks, not {wanted}",
            client.chunk_positions().len()
        );
        client.seen_in(Duration::from_millis(100)).await.unwrap();
    }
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
    let deadline = clock::now() + PATIENCE;
    let mut got = Vec::new();
    while !done(&got) && clock::now() < deadline {
        got.extend(read(client, Duration::from_millis(100)).await.unwrap());
    }
    got
}

/// What the fight shows the client until `done` holds for all of it.
pub async fn fought_until(
    client: &mut TestClient,
    done: impl Fn(&[Fought]) -> bool,
) -> Vec<Fought> {
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    until(client, read, done).await
}

/// Waits `ms` milliseconds, fixed as there is nothing to wait for, and fails when `read`
/// gathers something that is `wrong`. Returns all that it gathered.
pub async fn none_in<T: std::fmt::Debug>(
    client: &mut TestClient,
    ms: u64,
    read: impl AsyncFnMut(&mut TestClient, Duration) -> Result<Vec<T>, ClientError>,
    wrong: impl Fn(&T) -> bool,
) -> Vec<T> {
    let got = clock::during(client, ms, read).await;
    let found: Vec<&T> = got.iter().filter(|s| wrong(s)).collect();
    assert!(found.is_empty(), "{found:?}");
    got
}

/// [`none_in`] for what the client sees, apart from what [`seen`] leaves out.
pub async fn nothing_for(client: &mut TestClient, ms: u64, wrong: impl Fn(&Seen) -> bool) {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    none_in(client, ms, read, |s: &Seen| shown(s) && wrong(s)).await;
}

/// [`none_in`] for what the client sees of others.
pub async fn no_others_for(
    client: &mut TestClient,
    ms: u64,
    wrong: impl Fn(&Other) -> bool,
) -> Vec<Other> {
    let read = async |c: &mut TestClient, time| c.others_for(time).await;
    none_in(client, ms, read, wrong).await
}

/// Waits `ms` milliseconds in which the client must go on to see what `holds`, such as a
/// block that nothing may change.
pub async fn stays(client: &mut TestClient, ms: u64, holds: impl Fn(&TestClient) -> bool) {
    assert!(holds(client), "it is not there: {:#?}", logs::lines());
    for _ in 0..ms.div_ceil(100) {
        seen(client, 100).await;
        assert!(holds(client), "it did not stay: {:#?}", logs::lines());
    }
}

/// What the client sees until `done` holds for the client and all of it, such as a block that
/// changes and what drops with it. Fails after [`PATIENCE`].
pub async fn seen_until(
    client: &mut TestClient,
    done: impl Fn(&TestClient, &[Seen]) -> bool,
) -> Vec<Seen> {
    let deadline = clock::now() + PATIENCE;
    let mut got = Vec::new();
    while !done(client, &got) {
        let late = clock::now() >= deadline;
        assert!(!late, "{got:?} {:#?}", logs::lines());
        got.extend(seen(client, 100).await);
    }
    got
}

/// What the client sees while `instance` ticks `ticks` more times, such as while a dig goes
/// on: a busy machine ticks slower than 20 a second.
pub async fn seen_for_ticks(instance: &Instance, client: &mut TestClient, ticks: u64) -> Vec<Seen> {
    let clock = instance.kernel_stats();
    let until = clock.ticks() + ticks;
    seen_until(client, |_, _| clock.ticks() >= until).await
}

/// What the client sees of others until `done` holds for all of it.
pub async fn others_until(client: &mut TestClient, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
    let read = async |c: &mut TestClient, time| c.others_for(time).await;
    until(client, read, done).await
}

/// What the client sees of others until `done` holds, and what was on its way by then: a cow
/// that is summoned after it comes last.
pub async fn watch(
    instance: &Instance,
    client: &mut TestClient,
    done: impl Fn(&[Other]) -> bool,
) -> Vec<Other> {
    let mut got = others_until(client, &done).await;
    assert!(done(&got), "{got:?}");
    super::scene::summon(instance, "cow", [-8.0, 63.0, -8.0], "{NoAI:1b}");
    let after = others_until(client, |got| super::mobs::spawned(got, "cow") > 0).await;
    got.extend(after);
    got
}

/// What the client sees of others in the next `ms` milliseconds.
pub async fn others(client: &mut TestClient, ms: u64) -> Vec<Other> {
    let read = async |c: &mut TestClient, time| c.others_for(time).await;
    clock::during(client, ms, read).await
}

/// What the client sees in the next `ms` milliseconds.
pub async fn seen(client: &mut TestClient, ms: u64) -> Vec<Seen> {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let mut got = clock::during(client, ms, read).await;
    got.retain(shown);
    got
}

/// Leaves out waypoints, advancements and recipes: every other player and what a test gives
/// bring them, and the tests of those read them themselves.
fn shown(s: &Seen) -> bool {
    !matches!(
        s,
        Seen::Waypoint(_) | Seen::Advancements { .. } | Seen::Book(_)
    )
}

/// Waits until the client sees `want`, and then a while: it must see nothing else.
pub async fn hears_only(client: &mut TestClient, want: &Seen) {
    let mut got = seen_until(client, |_, got| got.contains(want)).await;
    got.retain(shown);
    assert_eq!(got, std::slice::from_ref(want));
    nothing_for(client, 800, |_| true).await;
}

/// Says a line as the player `name` and waits until the client reads it back: the instance
/// has then handled what the client sent before. Returns what the client saw up to the line.
pub async fn round_trip(client: &mut TestClient, name: &str) -> Vec<Seen> {
    client.say("here").await.unwrap();
    let line = message(&format!("<{name}> here"));
    seen_until(client, |_, got| got.contains(&line)).await
}

pub fn message(text: &str) -> Seen {
    Seen::Message(text.to_owned())
}

pub fn respawn(dimension: &str, position: (f64, f64, f64)) -> Seen {
    Seen::Respawn {
        dimension: dimension.to_owned(),
        position,
        rotation: (0.0, 0.0),
    }
}

/// The ID of an entity type in the registry of the data generator.
pub fn entity_kind(name: &str) -> i32 {
    super::building::registry_id("entity_type", name)
}

/// The messages up to and with `last`, or until none comes for `wait`.
pub async fn messages_until(client: &mut TestClient, last: &str, wait: Duration) -> Vec<String> {
    let mut said = Vec::new();
    while said.last().is_none_or(|m| m != last) {
        match client.next_seen(wait).await.unwrap() {
            Some(Seen::Message(m)) => said.push(m),
            Some(_) => {}
            None => break,
        }
    }
    said
}

/// Every file of a stored world, with its bytes: the file itself, or the files of its folder.
pub fn files(path: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    if path.is_file() {
        out.insert(path.to_path_buf(), std::fs::read(path).unwrap());
        return out;
    }
    let mut folders = vec![path.to_path_buf()];
    while let Some(d) = folders.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                folders.push(p);
            } else {
                out.insert(p.clone(), std::fs::read(p).unwrap());
            }
        }
    }
    out
}
