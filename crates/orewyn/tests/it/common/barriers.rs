//! What a test waits for that the client is told of its fights, and console commands.

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, Seen, TestClient};

use super::answers::up_to_now;
use super::worlds::until;

/// Runs `command` on the console and returns what `client` sees until it has run.
pub async fn command_seen(
    instance: &Instance,
    client: &mut TestClient,
    command: &str,
) -> Vec<Seen> {
    instance.command(command);
    up_to_now(instance, client).await
}

/// What happens to the client's own player until `done` holds for all of it.
pub async fn effects_until(
    client: &mut TestClient,
    done: impl Fn(&[Effected]) -> bool,
) -> Vec<Effected> {
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    until(client, read, done).await
}

/// What the client sees of fights until `done` holds for all of it.
pub async fn fights_until(
    client: &mut TestClient,
    done: impl Fn(&[Fought]) -> bool,
) -> Vec<Fought> {
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    until(client, read, done).await
}

/// Lets `ticks` ticks of the game pass, as a cooldown takes, while `client` reads what it is
/// told of fights.
pub async fn ticks_pass(instance: &Instance, client: &mut TestClient, ticks: u64) -> Vec<Fought> {
    let stats = instance.kernel_stats();
    let end = stats.ticks() + ticks;
    fights_until(client, |_| stats.ticks() >= end).await
}
