//! What a test waits for in what happens to a player: its effects and its fights.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{ClientError, Effected, Fought, TestClient};

use super::worlds::{fought_until, until};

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

/// [`super::worlds::nothing_for`] of effects.
pub async fn no_effect_for(client: &mut TestClient, ms: u64, wrong: impl Fn(&Effected) -> bool) {
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    nothing_of(client, ms, read, wrong).await;
}

/// [`super::worlds::nothing_for`] of fights.
pub async fn no_fight_for(client: &mut TestClient, ms: u64, wrong: impl Fn(&Fought) -> bool) {
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    nothing_of(client, ms, read, wrong).await;
}

/// Fails when `read` gathers something `wrong` in `ms` milliseconds. There is nothing to wait
/// for, so this wait is a fixed one.
async fn nothing_of<T: std::fmt::Debug>(
    client: &mut TestClient,
    ms: u64,
    read: impl AsyncFnMut(&mut TestClient, Duration) -> Result<Vec<T>, ClientError>,
    wrong: impl Fn(&T) -> bool,
) {
    let got = super::clock::during(client, ms, read).await;
    let found: Vec<&T> = got.iter().filter(|s| wrong(s)).collect();
    assert!(found.is_empty(), "{found:?}");
}
