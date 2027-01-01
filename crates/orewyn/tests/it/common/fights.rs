//! What a test waits for in what happens to a player: its effects and its fights.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, TestClient};

use super::clock::{self, InGame};
use super::worlds::{fought_until, none_in, until};

/// What happens to the client's own player until `done` holds for all of it.
pub async fn effects_until(
    client: &mut TestClient,
    done: impl Fn(&[Effected]) -> bool,
) -> Vec<Effected> {
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    until(client, read, done).await
}

/// What the client is told of fights while `instance` ticks `ticks` more times, as a
/// cooldown takes.
pub async fn fought_for_ticks(
    instance: &Instance,
    client: &mut TestClient,
    ticks: u64,
) -> Vec<Fought> {
    let stats = instance.kernel_stats();
    let end = stats.ticks() + ticks;
    fought_until(client, |_| stats.ticks() >= end).await
}

/// [`none_in`] of effects.
pub async fn no_effect_for(client: &mut TestClient, ms: u64, wrong: impl Fn(&Effected) -> bool) {
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    none_in(client, ms, read, wrong).await;
}

/// [`none_in`] of fights.
pub async fn no_fight_for(client: &mut TestClient, ms: u64, wrong: impl Fn(&Fought) -> bool) {
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    none_in(client, ms, read, wrong).await;
}

/// Everything that a fight shows until `done` holds for it.
pub async fn fight(client: &mut TestClient, done: impl Fn(&[Fought]) -> bool) -> Vec<Fought> {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !done(&seen) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(client.fought_in(Duration::from_millis(100)).await.unwrap());
    }
    seen
}
