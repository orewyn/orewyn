//! Region scope: merges and splits of regions, and what a copy keeps.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::plugins::{self, region, stage};
use common::regions::{REGION_SCOPE, REGIONS, fly_to, texts};
use common::worlds::{join, seen};
use orewyn::tools::testclient::TestClient;

/// A client waits `ms` milliseconds and sends nothing.
async fn wait(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

/// Bob flies from far away to next to Ann in steps of 100 blocks.
async fn approach(bob: &mut TestClient, from: f64, to: f64) {
    let mut x = from;
    while x > to {
        x -= 100.0;
        fly_to(bob, x.max(to)).await;
        wait(120).await;
    }
}

async fn arrivals(id: &str, crate_name: &str) -> Vec<String> {
    common::logs::capture();
    let ms = vec![region(
        id.strip_prefix("test:region-").unwrap(),
        &["region"],
        "",
    )];
    let dir = stage(&[(crate_name, &ms)]).set(id, REGION_SCOPE);
    let instance = plugins::start(&dir, REGIONS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let _ = seen(&mut ann, 300).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let _ = seen(&mut bob, 300).await;
    fly_to(&mut bob, 600.0).await;
    let _ = seen(&mut bob, 400).await;
    approach(&mut bob, 600.0, 200.0).await;
    let got = texts(&seen(&mut bob, 800).await);
    instance.shutdown().await;
    got
}

#[tokio::test]
async fn a_plugin_with_hooks_keeps_its_state_across_a_merge_and_one_without_loses_it() {
    let kept = arrivals("test:region-keeper", "orewyn_test_region_hooks").await;
    assert!(
        kept.contains(&"4 arrivals in region 1".to_owned()),
        "{kept:?} {:#?}",
        common::logs::lines()
    );
    let lost = arrivals("test:region-forgetful", "orewyn_test_regions").await;
    assert!(
        lost.contains(&"3 arrivals in region 1".to_owned()),
        "{lost:?}"
    );
}

async fn split(id: &str, crate_name: &str) -> Vec<String> {
    common::logs::capture();
    let ms = vec![region(
        id.strip_prefix("test:region-").unwrap(),
        &["region"],
        "",
    )];
    let dir = stage(&[(crate_name, &ms)]).set(id, REGION_SCOPE);
    let instance = plugins::start(&dir, REGIONS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let _ = seen(&mut ann, 300).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let _ = seen(&mut bob, 300).await;
    // Bob walks away; the split comes after the delay of 20 ticks.
    for x in [100.0, 200.0, 300.0, 400.0, 500.0, 600.0] {
        fly_to(&mut bob, x).await;
        wait(120).await;
    }
    let got = texts(&seen(&mut bob, 1800).await);
    instance.shutdown().await;
    got
}

#[tokio::test]
async fn a_region_splits_after_the_delay_and_hooks_carry_the_state_to_the_new_region() {
    let kept = split("test:region-keeper", "orewyn_test_region_hooks").await;
    assert!(
        kept.contains(&"3 arrivals in region 2".to_owned()),
        "KEPT {kept:?}"
    );
    assert!(
        common::logs::has_line(&["region split", "minecraft.world.region.from=1"]),
        "{:#?}",
        common::logs::lines()
    );
    let lost = split("test:region-forgetful", "orewyn_test_regions").await;
    assert!(
        lost.contains(&"1 arrivals in region 2".to_owned()),
        "{lost:?}"
    );
}

#[tokio::test]
async fn a_short_gap_does_not_split_a_region() {
    common::logs::capture();
    let ms = vec![region("tell", &["region"], "")];
    let dir = stage(&[("orewyn_test_regions", &ms)]).set("test:region-tell", REGION_SCOPE);
    let instance = plugins::start(&dir, REGIONS).await;
    let (_ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    // Out and back within 20 ticks, a few times: the gap never lasts the delay.
    for _ in 0..3 {
        for x in [100.0, 200.0, 300.0, 200.0, 100.0, 0.5] {
            fly_to(&mut bob, x).await;
            wait(100).await;
        }
    }
    let got = texts(&seen(&mut bob, 200).await);
    assert!(!got.iter().any(|t| t.starts_with("region 2")), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_component_stays_with_the_player_when_the_player_changes_region() {
    let ms = vec![region("visits", &["region"], "")];
    let dir = stage(&[("orewyn_test_regions", &ms)]).set("test:region-visits", REGION_SCOPE);
    let instance = plugins::start(&dir, REGIONS).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    // The copy counts a visit each tick; a second later Bob is far away, in a new copy.
    let _ = seen(&mut bob, 1000).await;
    fly_to(&mut bob, 600.0).await;
    let got = texts(&seen(&mut bob, 600).await);
    let n: u32 = got
        .iter()
        .find_map(|t| t.strip_prefix("visits ")?.split(' ').next()?.parse().ok())
        .unwrap_or_else(|| panic!("no visits message in {got:?}"));
    assert!(got.iter().any(|t| t.ends_with("in region 2")), "{got:?}");
    assert!(n >= 10, "the count went on in the new region: {n}");
    instance.shutdown().await;
}
