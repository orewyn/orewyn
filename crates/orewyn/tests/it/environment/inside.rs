//! Wither roses and cauldrons act on who is in them (issue #2901).

use std::time::Duration;

use orewyn::tools::testclient::{Effected, Fought, TestClient};

use crate::common::building::{state, state_of};
use crate::common::worlds::until;
use crate::environment::{hurt, standing, watch};
use crate::minecarts::others;

/// The ID of Wither in the effect registry.
const WITHER: i32 = 19;

/// Waits until the client has the block state `want` at `at`.
async fn becomes(client: &mut TestClient, [x, y, z]: [i32; 3], want: Option<u32>) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    while client.block_at(x, y, z) != want {
        assert!(tokio::time::Instant::now() < deadline, "no {want:?}");
        others(client, 100).await;
    }
}

#[tokio::test]
async fn a_wither_rose_withers() {
    let (instance, mut ann) = standing("survival").await;
    instance.command("setblock 0 63 0 wither_rose");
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
    instance.command("difficulty peaceful");
    instance.command("setblock 0 63 0 wither_rose");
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
    instance.command("setblock 0 63 0 fire");
    let mut got = Vec::new();
    while !got.contains(&Fought::Burning(true)) {
        got.extend(watch(&mut ann, 100).await);
    }
    instance.command(&format!("setblock 0 63 0 {cauldron}"));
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
async fn a_powder_snow_cauldron_puts_out_a_burning_player_and_melts() {
    let water = state_of("water_cauldron[level=2]");
    put_out("powder_snow_cauldron[level=3]", water).await;
}
