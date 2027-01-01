//! A beacon and a conduit that `test:stations` claims: a client gets what the plugin gives
//! and not what vanilla would
//! ([ADR-0669](../../../../../docs/adr/ADR-0669-plugins-give-the-effects-of-beacons-and-conduits.md)).

use crate::common::clock;
use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, TestClient};

use crate::common::building::{joined, registry_id, start_plugins, world};
use crate::common::plugins::stage;
use crate::common::scene;

/// An instance in which the plugin claims both blocks.
async fn start() -> (Instance, TestClient) {
    let manifest = "id = \"test:stations\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:log/write\", \"host:recipes/read\"]\n\
         [blocks]\n\"minecraft:beacon\" = [\"beacon\"]\n\"minecraft:conduit\" = [\"conduit\"]\n";
    let dir = scene::add(stage(&[("orewyn_test_stations", &[manifest.to_owned()])]));
    let extra = world("survival", 0.5, None) + "lighting = \"vanilla:lighting\"\n";
    let instance = start_plugins(&dir, &extra).await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// The amplifier and the duration of the next start of the effect `name`; none of the
/// effects in `never` may start before it.
async fn given(ann: &mut TestClient, name: &str, never: &[&str]) -> (i32, i32) {
    let id = registry_id("mob_effect", name);
    let never: Vec<i32> = never.iter().map(|n| registry_id("mob_effect", n)).collect();
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        for event in ann.effected_in(Duration::from_millis(500)).await.unwrap() {
            if let Effected::Started {
                effect,
                amplifier,
                duration,
                ..
            } = event
            {
                assert!(!never.contains(&effect), "vanilla's effect {effect}");
                if effect == id {
                    return (amplifier, duration);
                }
            }
        }
        assert!(clock::now() < deadline, "no {name}");
    }
}

#[tokio::test]
async fn a_claimed_beacon_gives_what_its_plugin_says() {
    let (instance, mut ann) = start().await;
    // One layer of iron under the beacon.
    scene::fill(&instance, [1, 62, -1], [3, 62, 1], "iron_block");
    scene::block(&instance, [2, 63, 0], "beacon");
    // Vanilla gives nothing before a power is paid for; the plugin does.
    let (amplifier, duration) = given(&mut ann, "luck", &["speed"]).await;
    assert_eq!(amplifier, 1);
    assert!((180..=200).contains(&duration), "{duration}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_conduit_gives_what_its_plugin_says() {
    let (instance, mut ann) = start().await;
    // Far enough that the water that runs down does not reach Ann.
    scene::fill(&instance, [29, 66, -1], [31, 68, 1], "water");
    scene::block(&instance, [30, 67, 0], "conduit");
    // The three rings of the frame, five blocks wide.
    for a in -2_i32..=2 {
        for b in -2_i32..=2 {
            if a.abs() == 2 || b.abs() == 2 {
                let (x, y) = (30 + a, 67 + b);
                scene::block(&instance, [x, y, 0], "prismarine");
                scene::block(&instance, [x, 67, b], "prismarine");
                scene::block(&instance, [30, 67 + a, b], "prismarine");
            }
        }
    }
    // Ann stands dry below it.
    let (wet, duration) = given(&mut ann, "slow_falling", &["conduit_power"]).await;
    assert_eq!(wet, 0);
    assert!(duration > 0, "{duration}");
    // Rain makes Ann wet too.
    scene::weather(&instance, "rain 20000");
    let deadline = clock::now() + Duration::from_secs(30);
    while given(&mut ann, "slow_falling", &["conduit_power"]).await.0 != 1 {
        assert!(clock::now() < deadline, "rain does not reach the plugin");
    }
    instance.shutdown().await;
}
