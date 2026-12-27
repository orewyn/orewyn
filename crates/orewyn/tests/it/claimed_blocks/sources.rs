//! A beacon and a conduit that `test:stations` claims: a client gets what the plugin gives
//! and not what vanilla would
//! ([ADR-0668](../../../../../docs/adr/ADR-0668-plugins-give-the-effects-of-beacons-and-conduits.md)).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, TestClient};

use crate::common::building::{joined, providers, registry_id, world};
use crate::common::plugins::{config, stage};

/// An instance in which the plugin claims both blocks and `vanilla:crafting` is off.
async fn start() -> (Instance, TestClient) {
    let manifest = "id = \"test:stations\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:log/write\", \"host:recipes/read\"]\n\
         [blocks]\n\"minecraft:beacon\" = [\"beacon\"]\n\"minecraft:conduit\" = [\"conduit\"]\n";
    let dir = stage(&[("orewyn_test_stations", &[manifest.to_owned()])]);
    let extra = world("survival", 0.5, None)
        + "lighting = \"vanilla:lighting\"\n\
           [plugins.\"vanilla:crafting\"]\nenabled = false\n";
    let config = config(&dir, &extra);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// The amplifier and the duration of the next start of the effect `name`; none of the
/// effects in `never` may start before it.
async fn given(ann: &mut TestClient, name: &str, never: &[&str]) -> (i32, i32) {
    let id = registry_id("mob_effect", name);
    let never: Vec<i32> = never.iter().map(|n| registry_id("mob_effect", n)).collect();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        for event in ann.effected_for(Duration::from_millis(500)).await.unwrap() {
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
        assert!(Instant::now() < deadline, "no {name}");
    }
}

#[tokio::test]
async fn a_claimed_beacon_gives_what_its_plugin_says() {
    let (instance, mut ann) = start().await;
    // One layer of iron under the beacon.
    instance.command("fill 1 62 -1 3 62 1 iron_block");
    instance.command("setblock 2 63 0 beacon");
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
    instance.command("fill 29 66 -1 31 68 1 water");
    instance.command("setblock 30 67 0 conduit");
    // The three rings of the frame, five blocks wide.
    for a in -2_i32..=2 {
        for b in -2_i32..=2 {
            if a.abs() == 2 || b.abs() == 2 {
                let (x, y) = (30 + a, 67 + b);
                instance.command(&format!("setblock {x} {y} 0 prismarine"));
                instance.command(&format!("setblock {x} 67 {b} prismarine"));
                instance.command(&format!("setblock 30 {} {b} prismarine", 67 + a));
            }
        }
    }
    // Ann stands dry below it.
    let (wet, duration) = given(&mut ann, "slow_falling", &["conduit_power"]).await;
    assert_eq!(wet, 0);
    assert!(duration > 0, "{duration}");
    instance.shutdown().await;
}
