//! `orewyn:player/connection`: a plugin reads the figures of a client that sends
//! normally, in bursts and with packets that are refused.

use crate::common::scene;
use std::collections::BTreeMap;

use crate::common;

use common::plugins::{self, Dir};
use common::worlds::{TWO_WORLDS, join, nothing_for, seen, seen_until};
use orewyn::instance::replay::run;
use orewyn::kernel::replay::read;
use orewyn::model::{ClientAction, Input};
use orewyn::tools::testclient::protocol::generated::play::Clientbound;
use orewyn::tools::testclient::protocol::generated::play::serverbound::{ClientTickEnd, KeepAlive};
use orewyn::tools::testclient::{Seen, TestClient};

/// The test plugin.
fn health() -> Dir {
    scene::add(plugins::package_of("orewyn_test_health"))
}

/// What the plugin said in the next while, each figure added up over the ticks,
/// but `burst` and `budget`, which are the largest.
async fn figures(client: &mut TestClient) -> BTreeMap<String, u64> {
    added(&seen(client, 700).await)
}

/// The figures once each of `want` reaches its least, after which the plugin must report no
/// more of them, nor of a refused packet.
async fn figures_until(client: &mut TestClient, want: &[(&str, u64)]) -> BTreeMap<String, u64> {
    let reached = |sum: &BTreeMap<String, u64>| {
        want.iter()
            .all(|&(key, least)| sum.get(key).is_some_and(|&v| v >= least))
    };
    let got = seen_until(client, |_, got| reached(&added(got))).await;
    let refused = ["stale", "unasked", "invalid"];
    nothing_for(client, 700, |s| {
        let more = added(std::slice::from_ref(s));
        let keys = want.iter().map(|&(key, _)| key).chain(refused);
        keys.into_iter()
            .any(|key| more.get(key).is_some_and(|&v| v > 0))
    })
    .await;
    added(&got)
}

fn added(heard: &[Seen]) -> BTreeMap<String, u64> {
    let mut sum = BTreeMap::new();
    for heard in heard {
        let Seen::Message(text) = heard else { continue };
        let Some(figures) = text.strip_prefix("health ") else {
            continue;
        };
        let words: Vec<&str> = figures.split(' ').collect();
        for pair in words.chunks(2) {
            let value: u64 = pair[1].parse().unwrap();
            let total = sum.entry(pair[0].to_owned()).or_insert(0);
            match pair[0] {
                "burst" | "budget" => *total = value.max(*total),
                _ => *total += value,
            }
        }
    }
    sum
}

#[tokio::test]
async fn a_plugin_reads_the_figures_of_a_client_that_sends_and_bursts() {
    let instance = plugins::start(&health(), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // What the join sent is not what this test counts.
    figures(&mut ann).await;

    ann.move_to(1.0, 63.0, 1.0).await.unwrap();
    let normal = figures_until(&mut ann, &[("moves", 1)]).await;
    assert_eq!(normal["moves"], 1, "{normal:?}");
    assert!(normal["bytes"] >= 25, "{normal:?}");
    assert_eq!(normal["stale"] + normal["unasked"] + normal["invalid"], 0);

    let burst: Vec<_> = (0..200).map(|_| ClientTickEnd).collect();
    ann.send_together(&burst).await.unwrap();
    let burst = figures_until(&mut ann, &[("other", 200)]).await;
    assert_eq!(burst["other"], 200, "{burst:?}");
    assert!(burst["burst"] > 32, "{burst:?}");
    assert!(burst["budget"] > normal["budget"], "{burst:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_why_packets_were_refused() {
    let instance = plugins::start(&health(), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    figures(&mut ann).await;

    ann.send_packet(&KeepAlive { id: -5 }).await.unwrap();
    ann.move_to(f64::NAN, 63.0, 1.0).await.unwrap();
    // Before the teleport: while one is pending, the move would count as stale.
    let refused = figures_until(&mut ann, &[("unasked", 1), ("invalid", 1)]).await;
    assert_eq!(refused["unasked"], 1, "{refused:?}");
    assert_eq!(refused["invalid"], 1, "{refused:?}");

    scene::teleport(
        &scene::In(&instance, "orewyn:lobby"),
        "Ann",
        [3.0, 63.0, 3.0],
    );
    // Reading the new position does not take it, so the teleport stays pending.
    while !matches!(
        ann.recv_play().await.unwrap(),
        Clientbound::PlayerPosition(_)
    ) {}
    ann.move_to(1.0, 63.0, 1.0).await.unwrap();
    let refused = figures_until(&mut ann, &[("stale", 1)]).await;
    assert_eq!(refused["stale"], 1, "{refused:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_replay_gives_the_same_figures() {
    let dir = health();
    let path = std::env::temp_dir().join(format!("orewyn-health-{}.orewynrpl", std::process::id()));
    let extra = format!(
        "{TWO_WORLDS}\n[replay]\nrecord = true\npath = {:?}\nfull-outputs = true\n",
        path.display().to_string()
    );
    let instance = plugins::start(&dir, &extra).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.send_together(&[ClientTickEnd, ClientTickEnd])
        .await
        .unwrap();
    figures(&mut ann).await;
    instance.shutdown().await;

    let file = read(&std::fs::read(&path).unwrap()).unwrap();
    let recorded =
        |i: &Input| matches!(i, Input::Acted(a) if matches!(a.action, ClientAction::Connection(_)));
    assert!(file.ticks.iter().any(|t| t.inputs.iter().any(recorded)));
    let outcome = run(&plugins::config(&dir, &extra), &file, Vec::new(), true).unwrap();
    assert_eq!(outcome.divergence, None);
    let _ = std::fs::remove_file(path);
}
