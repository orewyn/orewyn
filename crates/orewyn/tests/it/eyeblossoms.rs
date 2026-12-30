//! Eyeblossoms open at night and close by day, in the ground and in a flower pot.

use crate::common;
use crate::common::clock::count_ticks;

use std::time::Instant;

use common::building::{joined, plain, providers, registry_id, state, world};
use common::movement::PATIENCE;
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

const FLOWER: [i32; 3] = [2, 63, 0];
const POT: [i32; 3] = [3, 63, 0];

/// All that the client hears and sees until it has the blocks `flower` and `pot`, and was
/// told of the `sound` if one is named.
async fn turns(client: &mut TestClient, flower: &str, pot: &str, sound: Option<&str>) -> Vec<Seen> {
    let want = [(FLOWER, state(flower)), (POT, state(pot))];
    let deadline = Instant::now() + PATIENCE;
    let mut all = Vec::new();
    while want
        .iter()
        .any(|([x, y, z], s)| client.block_at(*x, *y, *z) != *s)
        || sound.is_some_and(|sound| !told(&all, sound))
    {
        assert!(Instant::now() < deadline, "no {flower} and {pot}");
        all.extend(seen(client, 100).await);
    }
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
    let worlds = world("creative", 0.5, None);
    // 4096 picks in a chunk section reach a given block in most ticks.
    let config = plain(&format!("{worlds}[tick]\nrandom-tick-speed = 4096\n"));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;

    instance.command("setblock 2 62 0 grass_block");
    instance.command("setblock 2 63 0 closed_eyeblossom");
    instance.command("setblock 3 63 0 potted_closed_eyeblossom");
    turns(
        &mut ann,
        "closed_eyeblossom",
        "potted_closed_eyeblossom",
        None,
    )
    .await;

    instance.command("time set midnight");
    let pot = "potted_open_eyeblossom";
    let night = turns(&mut ann, "open_eyeblossom", pot, Some("open_long")).await;
    assert!(told(&night, "open_long"), "{night:?}");

    instance.command("time set noon");
    let pot = "potted_closed_eyeblossom";
    let day = turns(&mut ann, "closed_eyeblossom", pot, Some("close_long")).await;
    assert!(told(&day, "close_long"), "{day:?}");
    instance.shutdown().await;
}
