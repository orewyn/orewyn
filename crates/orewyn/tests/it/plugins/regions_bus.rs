//! Region scope: messages between copies, scope limits and fault isolation.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, region, stage};
use common::regions::{REGION_SCOPE, REGIONS, fly_to, texts};
use common::worlds::{join, seen};

async fn start(name: &str) -> (orewyn::instance::Instance, plugins::Dir) {
    start_with(name, "").await
}

async fn start_with(name: &str, extra: &str) -> (orewyn::instance::Instance, plugins::Dir) {
    common::logs::capture();
    let id = format!("test:region-{name}");
    let dir =
        stage(&[("orewyn_test_regions", &[region(name, &["region"], "")])]).set(&id, REGION_SCOPE);
    (
        plugins::start(&dir, &format!("{REGIONS}{extra}")).await,
        dir,
    )
}

#[tokio::test]
async fn a_message_reaches_the_copy_of_the_region_it_names_and_says_where_it_came_from() {
    let (instance, _dir) = start("bus-to-1").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let _ = seen(&mut ann, 300).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let _ = seen(&mut bob, 300).await;
    fly_to(&mut bob, 600.0).await;
    let got = texts(&seen(&mut ann, 600).await);
    // Region 2 sent one message with sequence 0; it arrived in region 1.
    assert!(
        got.iter()
            .any(|t| t.starts_with("bus 2:") && t.ends_with("in region 1")),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_message_to_a_key_that_merged_away_goes_to_the_region_that_took_over() {
    let (instance, _dir) = start("bus-to-2").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    fly_to(&mut bob, 600.0).await;
    let _ = seen(&mut bob, 400).await;
    for x in [500.0, 400.0, 300.0, 200.0] {
        fly_to(&mut bob, x).await;
        let _ = seen(&mut bob, 120).await;
    }
    let _ = seen(&mut bob, 400).await;
    // Cat arrives in region 1, which now holds region 2: her copy sends to key 2.
    let (_cat, _) = join(&instance, "Cat").await;
    let got = texts(&seen(&mut ann, 800).await);
    assert!(
        got.iter()
            .any(|t| t.starts_with("bus 1:") && t.ends_with("in region 1")),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_message_to_a_key_that_never_existed_is_dropped_and_logged() {
    let (instance, _dir) = start("bus-to-9").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = texts(&seen(&mut ann, 600).await);
    assert!(!got.iter().any(|t| t.starts_with("bus ")), "{got:?}");
    assert!(common::logs::has_line(&[
        "a bus message was dropped",
        "minecraft.world.region.id=9"
    ]));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_handle_of_another_region_is_refused_with_outside_region() {
    let (instance, _dir) = start("outside").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let _ = seen(&mut ann, 300).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let _ = seen(&mut bob, 300).await;
    fly_to(&mut bob, 600.0).await;
    let got = texts(&seen(&mut ann, 800).await);
    assert!(
        got.iter()
            .any(|t| t.starts_with("result:") && t.contains("outside-region")),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_trap_in_one_region_leaves_the_other_regions_running() {
    // The trapping copy is renewed each time; the plugin stays on for the test.
    let (instance, _dir) =
        start_with("trap-2", "[plugin-limits]\ntraps-before-disable = 1000\n").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let _ = seen(&mut ann, 300).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let _ = seen(&mut bob, 300).await;
    fly_to(&mut bob, 600.0).await;
    let _ = seen(&mut bob, 400).await;
    let (mut cat, _) = join(&instance, "Cat").await;
    let got = texts(&seen(&mut cat, 600).await);
    assert!(got.contains(&"alive in region 1".to_owned()), "{got:?}");
    assert!(
        common::logs::has_line(&["trapped", "test:region-trap-2"]),
        "{:#?}",
        common::logs::lines()
    );
    assert!(
        !bob.is_closed().await,
        "the player of the trapping region stays connected"
    );
    instance.shutdown().await;
}
