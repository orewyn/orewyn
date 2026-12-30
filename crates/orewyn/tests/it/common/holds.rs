//! Waits for what a player holds and for what the client shows.

use crate::common::clock;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use super::logs;
use super::movement::PATIENCE;
use super::worlds::{nothing_for, seen_until, until};

/// Waits until what the client shows `holds`, such as an entity that appears.
pub async fn until_holds(client: &mut TestClient, holds: impl Fn(&TestClient) -> bool) {
    let deadline = clock::now() + PATIENCE;
    while !holds(client) {
        let late = clock::now() >= deadline;
        assert!(!late, "it did not come: {:#?}", logs::lines());
        client.seen_for(Duration::from_millis(100)).await.unwrap();
    }
}

/// Gives `name` one `item` and waits until it is in the first slot of its hotbar.
pub async fn given(instance: &Instance, client: &mut TestClient, name: &str, item: &str) {
    instance.command(&format!("give {name} {item}"));
    let want = super::inventory::some(item, 1);
    let held = |s: &Seen| matches!(s, Seen::Screen(s) if s.window == 0 && s.at(36) == want);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(client, read, |got| got.iter().any(held)).await;
    assert!(got.iter().any(held), "{item} did not come: {got:?}");
}

/// What the client sees until `count` things came, and then a while in which nothing more may
/// come.
pub async fn seen_exactly(client: &mut TestClient, count: usize) -> Vec<Seen> {
    let got = seen_until(client, |_, got| got.len() >= count).await;
    nothing_for(client, 800, |_| true).await;
    got
}
