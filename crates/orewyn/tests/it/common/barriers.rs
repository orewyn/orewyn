//! What a test waits for before its next step, when the client is shown nothing of its own
//! for it.

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use super::worlds::{fights_until, message, seen_until};

/// The sequence number of [`handled`]: above what any test counts to, so that the instance
/// acknowledges it also when another dig or use shares its tick.
const BARRIER: i32 = i32::MAX;

/// Runs `command` on the console and waits until `client`, who plays as `name`, is past it.
/// Returns what it saw meanwhile.
pub async fn command_seen(
    instance: &Instance,
    client: &mut TestClient,
    name: &str,
    command: &str,
) -> Vec<Seen> {
    instance.command(command);
    instance.command(&format!("tellraw {name} \"done\""));
    let got = seen_until(client, |got| got.contains(&message("done"))).await;
    assert!(got.contains(&message("done")), "{got:?}");
    got
}

/// Waits until the instance has handled what `client` sent before this: it takes the actions
/// of a client in their order, and acknowledges a dig that it is told to give up. Returns
/// what the client saw meanwhile.
pub async fn handled(client: &mut TestClient) -> Vec<Seen> {
    let stage = PlayerActionKind::AbortDestroyBlock;
    client
        .dig(stage, [0, 0, 0], BlockFace::Down, BARRIER)
        .await
        .unwrap();
    let ack = Seen::BlockAck(BARRIER);
    let mut got = seen_until(client, |got| got.contains(&ack)).await;
    assert!(got.contains(&ack), "{got:?}");
    got.retain(|s| *s != ack);
    got
}

/// Lets `ticks` ticks of the game pass, as a cooldown takes, while `client` reads what it is
/// told of fights.
pub async fn ticks_pass(instance: &Instance, client: &mut TestClient, ticks: u64) -> Vec<Fought> {
    let stats = instance.kernel_stats();
    let end = stats.ticks() + ticks;
    fights_until(client, |_| stats.ticks() >= end).await
}
