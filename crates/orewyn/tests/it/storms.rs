//! What rain and thunderstorms do beside the sky: Channeling and Riptide tridents, Conduit
//! Power and the monsters of a dark day (issues #751 and #878).

use crate::common::clock;
use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, Other, Seen, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::common::answers::up_to_now;
use crate::enchanted_tools::{ann, equip};
use crate::weather::flat;
use common::building::{joined, mob_world, registry_id, start, world};
use common::fights::fought_for_ticks;
use common::inventory::Player;
use common::mobs::spawned;
use common::sky::darkens;
use common::worlds::{fought_until, no_others_for, others_until, seen_until};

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

fn thunder(s: &Seen) -> bool {
    matches!(s, Seen::PlayedSound { name, .. } if name == "minecraft:item.trident.thunder")
}

fn bolt(o: &Other) -> bool {
    spawned(std::slice::from_ref(o), "lightning_bolt") > 0
}

/// The kinds of the entities that appear for `client` in the next `ms` milliseconds.
async fn appeared(client: &mut TestClient, ms: u64) -> Vec<i32> {
    spawned_kinds(client.others_in(Duration::from_millis(ms)).await.unwrap())
}

fn spawned_kinds(got: Vec<Other>) -> Vec<i32> {
    got.into_iter()
        .filter_map(|seen| match seen {
            Other::Spawned { kind, .. } => Some(kind),
            _ => None,
        })
        .collect()
}

/// Waits for the trident's bolt to appear for Bob and its thunder to reach Ann.
async fn strikes(ann: &mut Player, bob: &mut TestClient) {
    let got = others_until(bob, |got| got.iter().any(bolt)).await;
    assert!(got.iter().any(bolt), "{got:?}");
    seen_until(&mut ann.client, |_, got| got.iter().any(thunder)).await;
}

#[tokio::test]
async fn a_channeling_trident_calls_lightning_on_whom_it_hits_in_a_thunderstorm() {
    let (instance, mut ann, mut bob) = channeler().await;
    darkens(&instance, &mut ann, true).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    strikes(&mut ann, &mut bob).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_channeling_trident_calls_no_lightning_without_a_thunderstorm() {
    let (instance, mut ann, mut bob) = channeler().await;
    darkens(&instance, &mut ann, false).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let hit = Fought::Health(12.0);
    let got = fought_until(&mut bob, |got| got.contains(&hit)).await;
    assert!(got.contains(&hit), "{got:?}");
    let got = up_to_now(&instance, &mut ann.client).await;
    assert!(!got.iter().any(thunder), "{got:?}");
    no_others_for(&mut bob, 500, bolt).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_channeling_trident_calls_lightning_on_a_lightning_rod() {
    let (instance, mut ann, mut bob) = channeler().await;
    bob.move_to(0.5, 63.0, 6.5).await.unwrap();
    instance.command("setblock 1 63 0 lightning_rod");
    darkens(&instance, &mut ann, true).await;
    // Down into the side of the rod, one block to the east.
    shoot(&mut ann.client, (-90.0, 45.0), 700).await;
    strikes(&mut ann, &mut bob).await;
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
    let dry = fought_for_ticks(&instance, &mut bob, 12).await;
    assert!(
        !dry.iter().any(|f| matches!(f, Fought::Health(_))),
        "{dry:?}"
    );

    darkens(&instance, &mut ann, false).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let hit = Fought::Health(12.0);
    let wet = fought_until(&mut bob, |got| got.contains(&hit)).await;
    assert!(wet.contains(&hit), "{wet:?}");
    instance.shutdown().await;
}

/// Whether Conduit Power starts for `client` within `time`.
async fn conduit_power(client: &mut TestClient, time: Duration) -> bool {
    let power = registry_id("mob_effect", "conduit_power");
    let deadline = clock::now() + time;
    while clock::now() < deadline {
        let got = client.effected_in(Duration::from_millis(500)).await;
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
    let config = mob_world("creative");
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
    let stats = instance.kernel_stats();
    let end = stats.ticks() + 60;
    let got = others_until(&mut ann, |_| stats.ticks() >= end).await;
    let kinds = spawned_kinds(got);
    assert!(!monster(&kinds), "{kinds:?}");

    instance.command("weather thunder 1000s");
    let deadline = clock::now() + Duration::from_secs(60);
    while !monster(&appeared(&mut ann, 500).await) {
        assert!(clock::now() < deadline, "no monster spawned");
    }
    instance.shutdown().await;
}
