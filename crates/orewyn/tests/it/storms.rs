//! What rain and thunderstorms do beside the sky: Channeling and Riptide tridents, Conduit
//! Power and the monsters of a dark day (issues #751 and #878).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, Other, Seen, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::enchanted_tools::{ann, equip};
use crate::weather::flat;
use common::building::{joined, registry_id, start, world};
use common::inventory::Player;

/// Numbers in the enchantment registry.
const CHANNELING: i32 = 5;
const RIPTIDE: i32 = 32;

/// The first hotbar slot in the player's window.
const HAND: i16 = 36;

/// Ann with a Channeling trident and Bob four blocks to the east, on open stone.
async fn channeler() -> (Instance, Player, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    instance.command("gamerule spawn_monsters false");
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    equip(&instance, &mut ann, HAND, "trident", (CHANNELING, 1), 0).await;
    (instance, ann, bob)
}

/// The kinds of the entities that appear for `client` in the next `ms` milliseconds.
async fn appeared(client: &mut TestClient, ms: u64) -> Vec<i32> {
    let got = client.others_for(Duration::from_millis(ms)).await.unwrap();
    got.into_iter()
        .filter_map(|seen| match seen {
            Other::Spawned { kind, .. } => Some(kind),
            _ => None,
        })
        .collect()
}

/// Whether the trident's thunder is among what `client` sees next.
async fn thunder_heard(client: &mut TestClient) -> bool {
    let got = client.seen_for(Duration::from_millis(500)).await.unwrap();
    got.iter().any(
        |s| matches!(s, Seen::PlayedSound { name, .. } if name == "minecraft:item.trident.thunder"),
    )
}

/// Waits for the sky to be as dark as the console line makes it.
async fn weather(instance: &Instance, ann: &mut Player, line: &str) {
    instance.command(line);
    ann.wait(7_000).await;
}

#[tokio::test]
async fn a_channeling_trident_calls_lightning_on_whom_it_hits_in_a_thunderstorm() {
    let (instance, mut ann, mut bob) = channeler().await;
    weather(&instance, &mut ann, "weather thunder 1000s").await;
    let bolt = registry_id("entity_type", "lightning_bolt");
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let kinds = appeared(&mut bob, 1_500).await;
    assert!(kinds.contains(&bolt), "{kinds:?}");
    assert!(thunder_heard(&mut ann.client).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_channeling_trident_calls_no_lightning_without_a_thunderstorm() {
    let (instance, mut ann, mut bob) = channeler().await;
    weather(&instance, &mut ann, "weather rain 1000s").await;
    let bolt = registry_id("entity_type", "lightning_bolt");
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    assert!(got.contains(&Fought::Health(12.0)), "{got:?}");
    assert!(!thunder_heard(&mut ann.client).await);
    let kinds = appeared(&mut bob, 500).await;
    assert!(!kinds.contains(&bolt), "{kinds:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_channeling_trident_calls_lightning_on_a_lightning_rod() {
    let (instance, mut ann, mut bob) = channeler().await;
    bob.move_to(0.5, 63.0, 6.5).await.unwrap();
    instance.command("setblock 1 63 0 lightning_rod");
    weather(&instance, &mut ann, "weather thunder 1000s").await;
    let bolt = registry_id("entity_type", "lightning_bolt");
    // Down into the side of the rod, one block to the east.
    shoot(&mut ann.client, (-90.0, 45.0), 700).await;
    let kinds = appeared(&mut bob, 1_500).await;
    assert!(kinds.contains(&bolt), "{kinds:?}");
    assert!(thunder_heard(&mut ann.client).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_riptide_trident_carries_its_thrower_in_rain() {
    let instance = flat("minecraft:plains").await;
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("gamemode survival Bob");
    ann.client.move_to(0.5, -60.0, 0.5).await.unwrap();
    bob.move_to(1.0, -60.0, 0.5).await.unwrap();
    equip(&instance, &mut ann, HAND, "trident", (RIPTIDE, 1), 0).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let dry = bob.fought_for(Duration::from_millis(600)).await.unwrap();
    assert!(
        !dry.iter().any(|f| matches!(f, Fought::Health(_))),
        "{dry:?}"
    );

    instance.command("weather rain 1000s");
    ann.wait(3_000).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let wet = bob.fought_for(Duration::from_millis(1_000)).await.unwrap();
    assert!(wet.contains(&Fought::Health(12.0)), "{wet:?}");
    instance.shutdown().await;
}

/// Whether Conduit Power starts for `client` within `time`.
async fn conduit_power(client: &mut TestClient, time: Duration) -> bool {
    let power = registry_id("mob_effect", "conduit_power");
    let deadline = Instant::now() + time;
    while Instant::now() < deadline {
        let got = client.effected_for(Duration::from_millis(500)).await;
        let started =
            |e: &Effected| matches!(e, Effected::Started { effect, .. } if *effect == power);
        if got.unwrap().iter().any(started) {
            return true;
        }
    }
    false
}

#[tokio::test]
async fn a_conduit_gives_conduit_power_to_a_player_in_rain() {
    let instance = flat("minecraft:plains").await;
    let mut ann = joined(&instance, "Ann").await;
    // Far enough that the water that runs out of the frame does not reach her.
    instance.command("tp Ann -14.5 -60 0.5");
    instance.command("fill 1 -56 -1 3 -54 1 water");
    instance.command("setblock 2 -55 0 conduit");
    // The three rings of the frame, five blocks wide.
    for a in -2_i32..=2 {
        for b in -2_i32..=2 {
            if a.abs() == 2 || b.abs() == 2 {
                instance.command(&format!("setblock {} {} 0 prismarine", 2 + a, b - 55));
                instance.command(&format!("setblock {} -55 {b} prismarine", 2 + a));
                instance.command(&format!("setblock 2 {} {b} prismarine", a - 55));
            }
        }
    }
    assert!(!conduit_power(&mut ann, Duration::from_secs(5)).await);
    instance.command("weather rain 1000s");
    assert!(conduit_power(&mut ann, Duration::from_secs(30)).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn monsters_spawn_by_day_in_a_thunderstorm() {
    let config = world("creative", 0.5, None).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    );
    let instance = start(&config, "stone").await;
    instance.command("gamerule advance_time false");
    instance.command("time set noon");
    let mut ann = joined(&instance, "Ann").await;
    // Not lightning, nor the horses that it brings.
    let monsters = [
        "zombie",
        "zombie_villager",
        "husk",
        "skeleton",
        "stray",
        "creeper",
        "spider",
        "enderman",
        "witch",
        "slime",
    ]
    .map(|name| registry_id("entity_type", name));
    let monster = |kinds: &[i32]| kinds.iter().any(|k| monsters.contains(k));
    let kinds = appeared(&mut ann, 3_000).await;
    assert!(!monster(&kinds), "{kinds:?}");

    instance.command("weather thunder 1000s");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !monster(&appeared(&mut ann, 500).await) {
        assert!(Instant::now() < deadline, "no monster spawned");
    }
    instance.shutdown().await;
}
