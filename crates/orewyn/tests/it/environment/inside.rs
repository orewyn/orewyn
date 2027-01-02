//! Wither roses and cauldrons act on who is in them (issue #2901).

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Effected, Fought, Other, TestClient};

use crate::common::building::{joined, state, state_of, with_mobs, world};
use crate::common::worlds::{others_until, stays, until};
use crate::environment::{hurt, standing, watch};
use crate::minecarts::others;
use orewyn::instance::Instance;

/// The ID of Wither in the effect registry.
const WITHER: i32 = 19;

/// Waits until the client has the block state `want` at `at`.
async fn becomes(client: &mut TestClient, [x, y, z]: [i32; 3], want: Option<u32>) {
    let deadline = clock::now() + Duration::from_secs(30);
    while client.block_at(x, y, z) != want {
        assert!(clock::now() < deadline, "no {want:?}");
        others(client, 100).await;
    }
}

#[tokio::test]
async fn a_wither_rose_withers() {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 63, 0], "wither_rose");
    let withered = |e: &Effected| matches!(e, Effected::Started { effect, duration: 40, .. } if *effect == WITHER);
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    let got = until(&mut ann, read, |got| got.iter().any(withered)).await;
    assert!(got.iter().any(withered), "{got:?}");
    assert_eq!(hurt(&mut ann, 1).await.len(), 1);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wither_rose_does_nothing_in_a_peaceful_world() {
    let (instance, mut ann) = standing("survival").await;
    scene::difficulty(&instance, "peaceful");
    scene::block(&instance, [0, 63, 0], "wither_rose");
    let got = watch(&mut ann, 1500).await;
    assert!(
        !got.iter().any(|f| matches!(f, Fought::Health(_))),
        "{got:?}"
    );
    instance.shutdown().await;
}

/// Sets Ann on fire, then puts `cauldron` around them, and waits until the flames are gone
/// and the block is `left`.
async fn put_out(cauldron: &str, left: Option<u32>) {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 63, 0], "fire");
    let mut got = Vec::new();
    while !got.contains(&Fought::Burning(true)) {
        got.extend(watch(&mut ann, 100).await);
    }
    scene::block(&instance, [0, 63, 0], cauldron);
    let mut got = Vec::new();
    while !got.contains(&Fought::Burning(false)) {
        got.extend(watch(&mut ann, 100).await);
    }
    becomes(&mut ann, [0, 63, 0], left).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_water_cauldron_puts_out_a_burning_player_and_loses_a_level() {
    let lower = state_of("water_cauldron[level=2]");
    put_out("water_cauldron[level=3]", lower).await;
    put_out("water_cauldron[level=1]", state("cauldron")).await;
}

#[tokio::test]
async fn powder_snow_puts_out_a_burning_player_and_stays() {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 63, 0], "fire");
    let mut got = Vec::new();
    while !got.contains(&Fought::Burning(true)) {
        got.extend(watch(&mut ann, 100).await);
    }
    scene::block(&instance, [0, 63, 0], "powder_snow");
    let mut got = Vec::new();
    while !got.contains(&Fought::Burning(false)) {
        got.extend(watch(&mut ann, 100).await);
    }
    let snow = state_of("powder_snow");
    stays(&mut ann, 500, |c| c.block_at(0, 63, 0) == snow).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_powder_snow_cauldron_puts_out_a_burning_player_and_melts() {
    let water = state_of("water_cauldron[level=2]");
    put_out("powder_snow_cauldron[level=3]", water).await;
}

/// An instance with the vanilla mobs, and Ann in survival in it.
async fn with_pigs() -> (Instance, TestClient) {
    let instance = scene::start(&with_mobs(&world("survival", 0.5, None)), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

#[tokio::test]
async fn a_wither_rose_withers_a_mob() {
    let (instance, mut ann) = with_pigs().await;
    scene::block(&instance, [3, 63, 0], "wither_rose");
    scene::summon(&instance, "pig", [3.5, 63.0, 0.5], "{NoAI:1b}");
    let shown =
        |e: &Effected| matches!(e, Effected::Particles { colors, .. } if !colors.is_empty());
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    let got = until(&mut ann, read, |got| got.iter().any(shown)).await;
    assert!(got.iter().any(shown), "{got:?}");
    instance.shutdown().await;
}

/// Whether an entity is shown with flames: the first bit of its shared flags.
pub(crate) fn burns(seen: &[Other]) -> bool {
    seen.iter().any(|o| {
        matches!(o, Other::Described { values, .. } if values.iter().any(|(index, value)| {
            *index == 0 && matches!(value, EntityDataValue::Byte { value } if value & 1 == 1)
        }))
    })
}

#[tokio::test]
async fn a_water_cauldron_puts_out_a_burning_mob_and_loses_a_level() {
    let (instance, mut ann) = with_pigs().await;
    scene::block(&instance, [3, 63, 0], "fire");
    scene::summon(&instance, "pig", [3.5, 63.0, 0.5], "{NoAI:1b}");
    let got = others_until(&mut ann, burns).await;
    assert!(burns(&got), "{got:?}");
    scene::block(&instance, [3, 63, 0], "water_cauldron[level=3]");
    becomes(&mut ann, [3, 63, 0], state_of("water_cauldron[level=2]")).await;
    instance.shutdown().await;
}
