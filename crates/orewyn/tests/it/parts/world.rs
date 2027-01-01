//! What the world no longer does by itself: the day, mobs, fishing and commands.

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::off;
use crate::common;
use crate::fishing::{pool_on, use_rod};
use common::beds::{bed, said, stand};
use common::building::{joined, seen_until_ack, start, with_mobs, world};
use common::lists::Lists;
use common::worlds::{entity_kind, no_others_for, nothing_for, others_until, seen, stays, until};

async fn started(mode: &str, part: &str) -> Instance {
    let config = format!("{}{}", world(mode, 0.5, None), off(&[part]));
    scene::start(&config, "stone").await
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
    stays(&mut ann, 1_500, |c| day(c) == first).await;
    // The time is still a value that is set and shown.
    scene::time(&instance, 13_000);
    for _ in 0..600 {
        if day(&ann) == 13_000 {
            break;
        }
        seen(&mut ann, 100).await;
    }
    assert_eq!(day(&ann), 13_000);
    instance.shutdown().await;
}

#[tokio::test]
async fn without_sleep_a_bed_does_nothing() {
    let instance = started("survival", "vanilla:sleep").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    scene::time(&instance, 13_000);
    bed(&instance, "red_bed");
    seen(&mut ann, 300).await;
    ann.use_item_on([1, 63, 0], BlockFace::Up, 1).await.unwrap();
    let got = seen_until_ack(&mut ann, 1).await;
    assert!(!said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(!said(&got, "sleep.skipping_night"), "{got:?}");
    nothing_for(&mut ann, 1_500, |s| {
        let got = std::slice::from_ref(s);
        said(got, "block.minecraft.set_spawn") || said(got, "sleep.skipping_night")
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_mobs_the_night_brings_none() {
    let config = format!("{}{}", world("creative", 0.5, None), off(&["vanilla:mobs"]));
    let config = with_mobs(&config);
    let instance = scene::start(&config, "stone").await;
    scene::gamerule(&instance, "advance_time", false);
    scene::time(&instance, 18_000);
    let mut ann = joined(&instance, "Ann").await;
    let spawned = |o: &Other| matches!(o, Other::Spawned { .. });
    no_others_for(&mut ann, 5_000, spawned).await;
    // One that a plugin adds still comes.
    scene::summon(&instance, "cow", [2.0, 63.0, 2.0], "");
    let got = others_until(&mut ann, |got| got.iter().any(spawned)).await;
    assert!(got.iter().any(spawned), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_fishing_no_fish_bites() {
    let instance = started("survival", "vanilla:fishing").await;
    let (instance, mut ann, _bob) = pool_on(instance).await;
    use_rod(&mut ann, (-90.0, 20.0), 1).await;
    // With Lure III a bite comes within 20 seconds.
    let splash = "minecraft:entity.fishing_bobber.splash";
    let bit = |s: &Seen| matches!(s, Seen::PlayedSound { name, .. } if name == splash);
    nothing_for(&mut ann.client, 22_000, bit).await;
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
    let unknown = |s: &Seen| matches!(s, Seen::Message(m) if m.starts_with("Unknown"));
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut ann, read, |got| got.iter().any(unknown)).await;
    assert!(got.iter().any(unknown), "{got:?}");
    let diamond = common::building::item("diamond");
    let given = |s: &Seen| matches!(s, Seen::Screen(s) if s.total(diamond) > 0);
    assert!(!got.iter().any(given), "{got:?}");
    nothing_for(&mut ann, 800, given).await;
    ann.command("list").await.unwrap();
    let listed = |s: &Seen| matches!(s, Seen::Message(m) if m.contains("Ann"));
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut ann, read, |got| got.iter().any(listed)).await;
    assert!(got.iter().any(listed), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_trading_a_villager_opens_no_screen() {
    let instance = started("survival", "vanilla:trading").await;
    let mut ann = joined(&instance, "Ann").await;
    let data = "{NoAI:1b,VillagerData:{profession:\"minecraft:farmer\",level:1,type:\"minecraft:plains\"}}";
    scene::summon(&instance, "villager", [1.5, 63.0, 1.5], data);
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
    nothing_for(&mut ann, 1_500, |s| matches!(s, Seen::Screen(_))).await;
    instance.shutdown().await;
}
