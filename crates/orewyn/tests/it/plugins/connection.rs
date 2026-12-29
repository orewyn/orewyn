//! `orewyn:player/connection`: a plugin reads the figures of a client that sends
//! normally, in bursts and with packets that are refused.

use crate::common::clock::hurry;
use std::collections::BTreeMap;

use crate::common;

use common::plugins::{self, Dir};
use common::worlds::{TWO_WORLDS, join, seen};
use orewyn::instance::replay::run;
use orewyn::kernel::replay::read;
use orewyn::model::{ClientAction, Input};
use orewyn::tools::testclient::protocol::generated::play::Clientbound;
use orewyn::tools::testclient::protocol::generated::play::serverbound::{ClientTickEnd, KeepAlive};
use orewyn::tools::testclient::{Seen, TestClient};

/// The test plugin.
fn health() -> Dir {
    plugins::package_of("orewyn_test_health")
}

/// What the plugin said in the next while, each figure added up over the ticks,
/// but `burst` and `budget`, which are the largest.
async fn figures(client: &mut TestClient) -> BTreeMap<String, u64> {
    let mut sum = BTreeMap::new();
    for heard in seen(client, 700).await {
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
    hurry();
    let instance = plugins::start(&health(), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // What the join sent is not what this test counts.
    figures(&mut ann).await;

    ann.move_to(1.0, 63.0, 1.0).await.unwrap();
    let normal = figures(&mut ann).await;
    assert_eq!(normal["moves"], 1, "{normal:?}");
    assert!(normal["bytes"] >= 25, "{normal:?}");
    assert_eq!(normal["stale"] + normal["unasked"] + normal["invalid"], 0);

    let burst: Vec<_> = (0..200).map(|_| ClientTickEnd).collect();
    ann.send_together(&burst).await.unwrap();
    let burst = figures(&mut ann).await;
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
    let refused = figures(&mut ann).await;
    assert_eq!(refused["unasked"], 1, "{refused:?}");
    assert_eq!(refused["invalid"], 1, "{refused:?}");

    instance.command("tp Ann 3 63 3");
    // Reading the new position does not take it, so the teleport stays pending.
    while !matches!(
        ann.recv_play().await.unwrap(),
        Clientbound::PlayerPosition(_)
    ) {}
    ann.move_to(1.0, 63.0, 1.0).await.unwrap();
    let refused = figures(&mut ann).await;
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
