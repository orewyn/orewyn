//! More of what the tests of placing, digging and plugins share: worlds with mobs, instances
//! with plugins, and Ann with items in her hands.

use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{DataComponent, InteractionHand};
use orewyn::tools::testclient::{Screen, Seen, TestClient};

use super::building::{
    HOTBAR, assert_blocks, item, joined, providers, seen_until_ack, start, state_of, world,
};
use super::inventory::Player;
use super::plugins::{self, Dir};
use super::worlds::{join, seen};

/// `config`, a [`world`], with the vanilla physics and mobs.
pub fn with_mobs(config: &str) -> String {
    let parts = "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator";
    config.replace("generator", parts)
}

/// Starts the plugins of `dir` on the flat world of [`providers`] with stone ground.
pub async fn start_plugins(dir: &Dir, extra: &str) -> Instance {
    let config = plugins::config(dir, extra);
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// Gives Ann each of `items`, and waits 300 ms after each.
pub async fn give_ann(instance: &Instance, ann: &mut Player, items: &[&str]) {
    for item in items {
        instance.command(&format!("give Ann {item}"));
        ann.wait(300).await;
    }
}

/// Fills Ann's first hotbar slot in creative mode and then returns to survival.
pub async fn hold_in_survival(
    instance: &Instance,
    ann: &mut Player,
    name: &str,
    count: i32,
    components: Vec<DataComponent>,
) {
    instance.command("gamemode creative Ann");
    ann.wait(300).await;
    ann.client
        .set_creative_stack(HOTBAR, item(name), count, components)
        .await
        .unwrap();
    ann.wait(300).await;
    instance.command("gamemode survival Ann");
}

/// Waits until the instance has handled what the client sent before this: a use of the item
/// in its empty hand is acknowledged after it. `sequence` is one that the client has not used.
pub async fn handled(client: &mut TestClient, sequence: i32) -> Vec<Seen> {
    client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), sequence)
        .await
        .unwrap();
    seen_until_ack(client, sequence).await
}

/// The player's inventory as the last screen of window 0 in `events` shows it.
pub fn inventory(events: &[Seen]) -> Option<&Screen> {
    events.iter().rev().find_map(|e| match e {
        Seen::Screen(s) if s.window == 0 => Some(s),
        _ => None,
    })
}

/// Joins `name`, who stands at the spawn point, and reads for `ms` milliseconds.
pub async fn standing(instance: &Instance, name: &str, ms: u64) -> Player {
    let (mut client, _) = join(instance, name).await;
    client.move_to(0.5, 63.0, 0.5).await.unwrap();
    let mut player = Player::new(client);
    player.wait(ms).await;
    player
}

/// Ann on an instance that starts again. What came with the join is gone, so she leaves and
/// comes back to see what the world kept.
pub async fn rejoined(config: &str) -> (Instance, TestClient) {
    let instance = start(config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("tp Ann 1000.5 63 0.5");
    ann.others_in(Duration::from_secs(2)).await.unwrap();
    instance.command("tp Ann 0.5 63 0.5");
    (instance, ann)
}

/// [`world`] in memory, with the spawn on the ground and vanilla's physics and mobs.
pub fn mob_world(mode: &str) -> String {
    with_mobs(&world(mode, 0.5, None))
}

/// Waits up to five seconds for the block at `at` to be `want`, and checks that it is.
pub async fn settles(client: &mut TestClient, at: [i32; 3], want: &str) {
    let want = state_of(want);
    let [x, y, z] = at;
    for _ in 0..50 {
        if client.block_at(x, y, z) == want {
            break;
        }
        seen(client, 100).await;
    }
    assert_blocks(client, &[(at, want)]);
}
