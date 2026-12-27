//! What the world no longer does by itself: the day, mobs, fishing and commands.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::off;
use crate::common;
use crate::fishing::{pool_on, use_rod};
use common::beds::{bed, said, stand};
use common::building::{joined, start, world};
use common::lists::Lists;
use common::worlds::{entity_kind, others_until, seen};

async fn started(mode: &str, part: &str) -> Instance {
    let config = format!("{}{}", world(mode, 0.5, None), off(&[part]));
    start(&config, "stone").await
}

fn day(client: &TestClient) -> i64 {
    client.time().unwrap().1
}

#[tokio::test]
async fn without_daylight_the_sun_stands_still() {
    let instance = started("survival", "vanilla:daylight").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    seen(&mut ann, 1_500).await;
    let first = day(&ann);
    seen(&mut ann, 1_500).await;
    assert_eq!(day(&ann), first);
    // The time is still a value that is set and shown.
    instance.command("time set night");
    seen(&mut ann, 500).await;
    assert_eq!(day(&ann), 13_000);
    instance.shutdown().await;
}

#[tokio::test]
async fn without_sleep_a_bed_does_nothing() {
    let instance = started("survival", "vanilla:sleep").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    instance.command("time set night");
    bed(&instance, "red_bed");
    seen(&mut ann, 300).await;
    ann.use_item_on([1, 63, 0], BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut ann, 1_500).await;
    assert!(!said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(!said(&got, "sleep.skipping_night"), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_mobs_the_night_brings_none() {
    let config = format!("{}{}", world("creative", 0.5, None), off(&["vanilla:mobs"])).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    );
    let instance = start(&config, "stone").await;
    instance.command("gamerule advance_time false");
    instance.command("time set midnight");
    let mut ann = joined(&instance, "Ann").await;
    let got = ann.others_for(Duration::from_secs(5)).await.unwrap();
    let spawned = |o: &Other| matches!(o, Other::Spawned { .. });
    assert!(!got.iter().any(spawned), "{got:?}");
    // One that a command adds still comes.
    instance.command("summon cow 2 63 2");
    let got = ann.others_for(Duration::from_secs(1)).await.unwrap();
    assert!(got.iter().any(spawned), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_fishing_no_fish_bites() {
    let instance = started("survival", "vanilla:fishing").await;
    let (instance, mut ann, _bob) = pool_on(instance).await;
    use_rod(&mut ann, (-90.0, 20.0), 1).await;
    // With Lure III a bite comes within 20 seconds.
    let got = ann.client.seen_for(Duration::from_secs(22)).await.unwrap();
    let splash = "minecraft:entity.fishing_bobber.splash";
    let bit = got
        .iter()
        .any(|s| matches!(s, Seen::PlayedSound { name, .. } if name == splash));
    assert!(!bit, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_commands_only_those_that_run_the_instance_are_left() {
    // Ann is an operator, in lists of the test's own.
    let lists = Lists::new("parts-commands");
    let config = format!(
        "{}{}{}",
        lists.toml(),
        world("survival", 0.5, None),
        off(&["vanilla:commands"])
    );
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann.command("give Ann diamond").await.unwrap();
    instance.command("give Ann diamond");
    let got = seen(&mut ann, 800).await;
    let unknown = |s: &Seen| matches!(s, Seen::Message(m) if m.starts_with("Unknown"));
    assert!(got.iter().any(unknown), "{got:?}");
    let given = got
        .iter()
        .any(|s| matches!(s, Seen::Screen(s) if s.total(common::building::item("diamond")) > 0));
    assert!(!given, "{got:?}");
    ann.command("list").await.unwrap();
    let got = seen(&mut ann, 800).await;
    let listed = |s: &Seen| matches!(s, Seen::Message(m) if m.contains("Ann"));
    assert!(got.iter().any(listed), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_trading_a_villager_opens_no_screen() {
    let instance = started("survival", "vanilla:trading").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command(
        "summon villager 1.5 63 1.5 {NoAI:1b,VillagerData:{profession:\"minecraft:farmer\",level:1,type:\"minecraft:plains\"}}",
    );
    let wanted = entity_kind("villager");
    let of = |o: &Other| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    };
    let got = others_until(&mut ann, |got| got.iter().any(|o| of(o).is_some())).await;
    let villager = got.iter().find_map(of).unwrap();
    ann.use_entity(villager, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = seen(&mut ann, 1_500).await;
    let opened = got.iter().any(|s| matches!(s, Seen::Screen(_)));
    assert!(!opened, "{got:?}");
    instance.shutdown().await;
}
