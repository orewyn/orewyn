//! Sneaking past a listener of a plugin earns `adventure/avoid_vibration` (issue #3741).

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::Told;
use crate::common::building::{joined, providers, world};
use crate::common::clock::count_ticks;
use crate::common::folders::vanilla_advancements;
use crate::common::mobs::spawned;
use crate::common::movement::PATIENCE;
use crate::common::plugins;
use crate::common::worlds::{messages_until, none_in, others_until};

const ADVANCEMENT: &str = "adventure/avoid_vibration";

/// Fails when `ann` earns it in the next twenty ticks. The other helpers leave out what
/// she is told of advancements.
async fn nothing_earned(ann: &mut TestClient) {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let earned = |s: &Seen| {
        let its = |(_, criterion): &(String, String)| criterion == "avoid_vibration";
        matches!(s, Seen::Advancements { obtained, .. } if obtained.iter().any(its))
    };
    none_in(ann, 1000, read, earned).await;
}

/// Walks three blocks along the line z = 0.5, far enough for a step, in `quarters` of a
/// block east of x = 0.5.
async fn walk(ann: &mut TestClient, quarters: impl Iterator<Item = u8>) {
    for i in quarters {
        let x = 0.5 + f64::from(i) * 0.25;
        ann.move_to(x, 63.0, 0.5).await.unwrap();
    }
}

#[tokio::test]
async fn sneaking_past_a_listener_earns_the_advancement() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let package = plugins::package_of("orewyn_test_vibrations");
    let config = world("creative", 0.5, Some(&folder))
        .replace("generator", "physics = \"vanilla:physics\"\ngenerator");
    let config = plugins::config(&package, &config);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    ann.sneak(true).await.unwrap();

    // Nothing listens.
    walk(&mut ann, 0..=12).await;
    nothing_earned(&mut ann).await;

    // Only listeners that do not count are in range. They are set a tick after the answer.
    ann.command("dull").await.unwrap();
    let said = messages_until(&mut ann, "dull", PATIENCE).await;
    assert_eq!(said.last().map(String::as_str), Some("dull"), "{said:?}");
    nothing_earned(&mut ann).await;
    walk(&mut ann, (0..=12).rev()).await;
    nothing_earned(&mut ann).await;

    ann.command("listen").await.unwrap();
    // The listeners are set in the tick that spawns the stand, before anyone sees it.
    let stand = |got: &[Other]| spawned(got, "armor_stand") > 0;
    assert!(stand(&others_until(&mut ann, stand).await));
    walk(&mut ann, 0..=12).await;
    Told::default()
        .hear(&mut ann, ADVANCEMENT, "avoid_vibration")
        .await;
    instance.shutdown().await;
}
