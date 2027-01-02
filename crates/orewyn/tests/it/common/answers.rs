//! What a client sees up to something that is known to come last, so that a test of commands
//! waits for its answer and not for a time.

use crate::common::clock;
use crate::common::worlds::message;
use std::sync::atomic::{AtomicU32, Ordering};

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use super::inventory::Player;
use super::logs;
use super::movement::PATIENCE;
use super::scene;
use super::worlds::{nothing_for, seen, until};

const MARK: &str = "end-of-answer-";

/// What the client sees until `done` holds for all of it, which it has to before
/// [`PATIENCE`] runs out.
pub async fn seen_until(client: &mut TestClient, done: impl Fn(&[Seen]) -> bool) -> Vec<Seen> {
    let mut got = read_until(client, done).await;
    unmarked(&mut got);
    got
}

/// Waits until the client has seen as much as `want`, which it must equal, and then a while:
/// it must see nothing else.
pub async fn hears_all(client: &mut TestClient, want: &[Seen]) {
    let got = seen_until(client, |got| got.len() >= want.len()).await;
    assert_eq!(got, want);
    nothing_for(client, 800, |_| true).await;
}

/// What the client sees until something of it says `words`.
pub async fn heard(client: &mut TestClient, words: &str) -> Vec<Seen> {
    seen_until(client, |got| format!("{got:?}").contains(words)).await
}

async fn read_until(client: &mut TestClient, done: impl Fn(&[Seen]) -> bool) -> Vec<Seen> {
    // A wait of `seen`, so that the same things are left out.
    let read = async |c: &mut TestClient, _| Ok(seen(c, 100).await);
    let got = until(client, read, &done).await;
    assert!(done(&got), "{got:?} {:#?}", logs::lines());
    got
}

/// Reads until `done` holds for what the client keeps, such as its command tree, or for what
/// the test reads beside it.
pub async fn until_client(client: &mut TestClient, done: impl Fn(&TestClient) -> bool) {
    let deadline = clock::now() + PATIENCE;
    while !done(client) {
        assert!(clock::now() < deadline, "{:#?}", logs::lines());
        seen(client, 100).await;
    }
}

/// Runs a command of the client and returns what it sees up to the answer: the client's next
/// command is one that does not exist, and everything before its refusal is returned. What a
/// later tick shows is not in it; wait for that with [`seen_until`].
pub async fn answered(client: &mut TestClient, line: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    let mark = mark();
    client.command(&mark).await.unwrap();
    before(client, &mark).await
}

/// What the client sees up to now: the scene plugin says something, and everything before it is
/// returned. It follows a command of the console, or one whose answer has already come.
pub async fn up_to_now(instance: &Instance, client: &mut TestClient) -> Vec<Seen> {
    let mark = mark();
    scene::tell(instance, "@a", &mark);
    before(client, &mark).await
}

/// Runs `command` on the console and returns what `client` sees until it has run.
pub async fn command_seen(
    instance: &Instance,
    client: &mut TestClient,
    command: &str,
) -> Vec<Seen> {
    instance.command(command);
    up_to_now(instance, client).await
}

impl Player {
    /// Waits until the instance has run what the console was told so far, and what that
    /// changed has arrived.
    pub async fn console_ran(&mut self, instance: &Instance) {
        let mark = mark();
        scene::tell(instance, "@a", &mark);
        self.until_said(|_, said| said.iter().any(|m| m.contains(&mark)))
            .await;
        self.synced().await;
    }
}

/// A word that no other mark of the test binary has.
fn mark() -> String {
    static MARKS: AtomicU32 = AtomicU32::new(0);
    format!("{MARK}{}-end", MARKS.fetch_add(1, Ordering::Relaxed))
}

async fn before(client: &mut TestClient, mark: &str) -> Vec<Seen> {
    let is_mark = |s: &Seen| matches!(s, Seen::Message(m) if m.contains(mark));
    let mut got = read_until(client, |got| got.iter().any(is_mark)).await;
    let end = got.iter().position(is_mark).unwrap_or(got.len());
    got.truncate(end);
    unmarked(&mut got);
    got
}

/// The mark is said to every player, so one of another's answer may be in what a
/// client sees.
fn unmarked(got: &mut Vec<Seen>) {
    got.retain(|s| !matches!(s, Seen::Message(m) if m.contains(MARK)));
}

/// Runs `command` and waits for the message `answer`.
pub async fn told(client: &mut TestClient, command: &str, answer: &str) {
    client.command(command).await.unwrap();
    let answer = message(answer);
    seen_until(client, |got| got.contains(&answer)).await;
}
