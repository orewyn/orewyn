//! A tick that a claimed block schedules for a change that a command makes counts from the
//! same tick as the core counts it
//! ([ADR-0651](../../../../../docs/adr/ADR-0651-block-hooks-post-their-changes-at-the-end.md)):
//! the observer of a plugin pulses in the tick in which vanilla's does.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::model::marked_tick;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{passes, state_of};
use crate::common::clock;
use crate::common::movement::PATIENCE;
use crate::common::scene;

use super::cut::{crops, start};

/// Where the observer stands. It looks south, at the block that the command sets.
const OBSERVER: [i32; 3] = [3, 64, 3];

/// How many ticks end between the one that shows the stone and the one that shows the
/// observer powered.
async fn ticks_until_powered(claimed: bool) -> u32 {
    let (instance, mut ann) = start(&crops(claimed), Vec::new()).await;
    let [x, y, z] = OBSERVER;
    scene::block(&instance, OBSERVER, "observer[facing=south]");
    passes(&mut ann, OBSERVER, "observer[facing=south]").await;
    // The pulse of its placing is over.
    clock::sleep(clock::game(500)).await;
    passes(&mut ann, OBSERVER, "observer[facing=south]").await;
    instance.kernel_stats().pace().mark_ticks();
    send_while_held(&instance, &format!("setblock {x} {y} {} stone", z + 1)).await;
    let ticks = marks_between(&mut ann, [x, y, z + 1], OBSERVER).await;
    instance.shutdown().await;
    ticks
}

/// Sends `command` while no tick runs, so that the next tick takes it in before its clock of
/// blocks moves on. A command that arrives on its own can also land after that, in a tick,
/// and then one tick more ends before the pulse.
async fn send_while_held(instance: &Instance, command: &str) {
    let stats = instance.kernel_stats();
    stats.pace().hold_at_multiple(1);
    let deadline = clock::now() + PATIENCE;
    while !stats.pace().is_held() {
        assert!(clock::now() < deadline, "the ticks did not stop");
        clock::sleep(Duration::from_millis(1)).await;
    }
    instance.command(command);
    stats.pace().release();
}

async fn marks_between(
    client: &mut TestClient,
    [x, y, z]: [i32; 3],
    [ox, oy, oz]: [i32; 3],
) -> u32 {
    let stone = state_of("stone");
    let powered = state_of("observer[facing=south,powered=true]");
    let mut ticks = 0;
    for _ in 0..2000 {
        let next = client.next_seen(Duration::from_millis(30)).await;
        let Some(Seen::Ping(id)) = next.expect("the client is connected") else {
            continue;
        };
        if marked_tick(id).is_none() {
            continue;
        }
        if client.block_at(ox, oy, oz) == powered {
            return ticks;
        }
        if client.block_at(x, y, z) == stone {
            ticks += 1;
        }
    }
    panic!("the observer never pulsed")
}

#[tokio::test]
async fn a_claimed_block_ticks_for_a_command_as_soon_as_vanilla_does() {
    let native = ticks_until_powered(false).await;
    assert_eq!(ticks_until_powered(true).await, native);
}
