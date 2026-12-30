//! A plugin reads when inside its tick each client message arrived, and a
//! replay gives it the same values (ADR-0486).

use crate::common::clock;
use std::time::Duration;

use orewyn::instance::replay::run;
use orewyn::kernel::replay::read;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::answers::seen_until;
use crate::common::clients::only;
use crate::common::plugins;
use crate::common::worlds::{TWO_WORLDS, join};

/// The tick and the arrival of two swings that are 5 ms apart.
async fn two_swings(ann: &mut TestClient) -> Vec<(u64, u64)> {
    ann.swing().await.unwrap();
    clock::sleep(Duration::from_millis(5)).await;
    ann.swing().await.unwrap();
    // The plugin says "swing" once it has recorded one.
    let swing = |s: &&Seen| matches!(s, Seen::Message(m) if m.starts_with("swing"));
    seen_until(ann, |got| got.iter().filter(swing).count() == 2).await;
    ann.custom_payload("test:arrivals", b"").await.unwrap();
    let answer = |s: &Seen| match s {
        Seen::Message(m) if m.starts_with("test:arrivals") => Some(m.clone()),
        _ => None,
    };
    let said = seen_until(ann, |got| got.iter().any(|s| answer(s).is_some())).await;
    let text = said.iter().find_map(answer).expect("the plugin answered");
    let swings = text.split_whitespace().skip(1);
    swings
        .map(|swing| {
            let (tick, after) = swing.split_once(':').unwrap();
            (tick.parse().unwrap(), after.parse().unwrap())
        })
        .collect()
}

#[tokio::test]
async fn two_clicks_of_one_tick_arrive_at_different_offsets_and_replay_the_same() {
    let dir = only("test:hands");
    let path = std::env::temp_dir().join(format!(
        "orewyn-test-{}-arrival.orewynrpl",
        std::process::id()
    ));
    let extra = format!(
        "{TWO_WORLDS}\n[replay]\nrecord = true\nfull-outputs = true\npath = {:?}\n",
        path.display().to_string()
    );
    let instance = plugins::start(&dir, &extra).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // A tick can end between the two swings: ask again until one did not.
    let mut same_tick = None;
    for _ in 0..50 {
        let got = two_swings(&mut ann).await;
        assert_eq!(got.len(), 2, "{got:?}");
        if got[0].0 == got[1].0 {
            same_tick = Some(got);
            break;
        }
    }
    let got = same_tick.expect("two swings of one tick");
    assert!(got[1].1 >= got[0].1 + 1_000, "5 ms apart: {got:?}");
    instance.shutdown().await;

    let file = read(&std::fs::read(&path).unwrap()).unwrap();
    let outcome = run(&plugins::config(&dir, &extra), &file, Vec::new(), false).unwrap();
    assert_eq!(outcome.divergence, None);
    let _ = std::fs::remove_file(path);
}
