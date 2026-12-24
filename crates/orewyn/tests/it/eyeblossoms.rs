//! Eyeblossoms open at night and close by day, in the ground and in a flower pot.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::{Duration, Instant};

use common::building::{joined, providers, registry_id, state, world};
use common::logs;
use common::worlds::seen;
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

const FLOWER: [i32; 3] = [2, 63, 0];
const POT: [i32; 3] = [3, 63, 0];

/// All that the client hears and sees until it has the blocks `flower` and `pot`.
async fn until(client: &mut TestClient, flower: &str, pot: &str) -> Vec<Seen> {
    let want = [(FLOWER, state(flower)), (POT, state(pot))];
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut all = Vec::new();
    while want
        .iter()
        .any(|([x, y, z], s)| client.block_at(*x, *y, *z) != *s)
    {
        assert!(Instant::now() < deadline, "no {flower} and {pot}");
        all.extend(seen(client, 100).await);
    }
    all.extend(seen(client, 500).await);
    all
}

/// Whether the client heard the sound and saw the particle of a flower that turned.
fn told(all: &[Seen], sound: &str) -> bool {
    let id = registry_id("sound_event", &format!("block.eyeblossom.{sound}"));
    let heard = all
        .iter()
        .any(|s| matches!(s, Seen::Sound(heard, ..) if *heard == id));
    let shown = all
        .iter()
        .any(|s| matches!(s, Seen::Particles(name, ..) if name.starts_with("Trail")));
    heard && shown
}

#[tokio::test]
async fn eyeblossoms_follow_the_time_of_day() {
    logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    // 4096 picks in a chunk section reach a given block in most ticks.
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{}\
         [tick]\nrandom-tick-speed = 4096\n",
        world("creative", 0.5, None)
    );
    let config = Config::from_toml(&text).expect("test config");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;

    instance.command("setblock 2 62 0 grass_block");
    instance.command("setblock 2 63 0 closed_eyeblossom");
    instance.command("setblock 3 63 0 potted_closed_eyeblossom");
    until(&mut ann, "closed_eyeblossom", "potted_closed_eyeblossom").await;

    instance.command("time set midnight");
    let night = until(&mut ann, "open_eyeblossom", "potted_open_eyeblossom").await;
    assert!(told(&night, "open_long"), "{night:?}");

    instance.command("time set noon");
    let day = until(&mut ann, "closed_eyeblossom", "potted_closed_eyeblossom").await;
    assert!(told(&day, "close_long"), "{day:?}");
    instance.shutdown().await;
}
