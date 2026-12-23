//! Region scope: one copy of a plugin for each region of a world.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, region, stage};
use common::regions::{REGION_SCOPE, REGIONS, fly_to, texts};
use common::worlds::{join, seen};

const REGIONS_CRATE: &str = "orewyn_test_regions";

fn counter() -> Vec<String> {
    vec![region("counter", &["region"], "")]
}

#[tokio::test]
async fn players_far_apart_are_in_different_regions_and_get_their_own_copy() {
    common::logs::capture();
    let ms = counter();
    let dir = stage(&[(REGIONS_CRATE, &ms)]).set("test:region-counter", REGION_SCOPE);
    let instance = plugins::start(&dir, REGIONS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let a = texts(&seen(&mut ann, 600).await);
    assert!(
        a.contains(&"1 players in region 1".to_owned()),
        "{a:?} {:#?}",
        common::logs::lines()
    );
    let (mut bob, _) = join(&instance, "Bob").await;
    let b = texts(&seen(&mut bob, 600).await);
    assert!(b.contains(&"2 players in region 1".to_owned()), "{b:?}");
    fly_to(&mut bob, 3000.0).await;
    let b = texts(&seen(&mut bob, 600).await);
    assert!(b.contains(&"1 players in region 2".to_owned()), "{b:?}");
    instance.shutdown().await;
}
