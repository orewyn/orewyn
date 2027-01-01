//! What the world no longer does by itself: the day and commands.

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use super::off;
use crate::common;
use common::beds::stand;
use common::building::{joined, start, world};
use common::lists::Lists;
use common::worlds::{nothing_for, seen, stays, until};

fn day(client: &TestClient) -> i64 {
    client.time().unwrap().1
}

#[tokio::test]
async fn the_sun_stands_still_until_the_time_is_set() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    seen(&mut ann, 1_500).await;
    let first = day(&ann);
    stays(&mut ann, 1_500, |c| day(c) == first).await;
    // The time is still a value that is set and shown.
    instance.command("time set night");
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
