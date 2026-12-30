//! What a test waits for in what happens to a player: its effects and its fights.

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, TestClient};

use super::clock::during;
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
    // One window, so that `during` checks the tick rate over all of it.
    let got = during(client, ms, read);
    got.await.iter().for_each(|e| assert!(!wrong(e), "{e:?}"));
}

/// [`super::worlds::nothing_for`] of fights.
pub async fn no_fight_for(client: &mut TestClient, ms: u64, wrong: impl Fn(&Fought) -> bool) {
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let got = during(client, ms, read);
    got.await.iter().for_each(|f| assert!(!wrong(f), "{f:?}"));
}
