//! Batching, order independence and react on join.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use common::{join, manifest, on_ping, over, ping, plugin, set, start, start_full, text, until};
use orewyn::kernel::{EventSettings, PluginSlot, TickOutput};
use orewyn::model::WorldSet;

const PING: &str = "[events.\"orewyn:status/ping\"]\n";

#[tokio::test]
async fn pings_of_one_tick_reach_a_plugin_in_one_call() {
    let calls = Arc::new(AtomicU32::new(0));
    let items = Arc::new(AtomicU32::new(0));
    let (c, i) = (Arc::clone(&calls), Arc::clone(&items));
    let (slot, _) = plugin(
        manifest("t:count", &format!("{PING}sets = [\"motd\"]\n")),
        move |input| {
            for b in &input.decide {
                c.fetch_add(1, Ordering::Relaxed);
                i.fetch_add(u32::try_from(b.items.len()).unwrap(), Ordering::Relaxed);
            }
            Ok(TickOutput {
                decided: on_ping(input, || vec![set("motd", text("x"))]),
                ..TickOutput::default()
            })
        },
    );
    let run = start(vec![slot], 3);
    let link = &run.link;
    let all = futures_join(link).await;
    assert_eq!(all, 10);
    assert_eq!(items.load(Ordering::Relaxed), 10);
    assert!(
        calls.load(Ordering::Relaxed) < 10,
        "{} calls",
        calls.load(Ordering::Relaxed)
    );
    run.kernel.shutdown();
}

async fn futures_join(link: &orewyn::model::EdgeLink) -> usize {
    let p = || ping(link);
    let all = tokio::join!(p(), p(), p(), p(), p(), p(), p(), p(), p(), p());
    [
        all.0, all.1, all.2, all.3, all.4, all.5, all.6, all.7, all.8, all.9,
    ]
    .len()
}

fn contender(id: &str, text_: &'static str) -> PluginSlot {
    let m = format!("{PING}decide = {{ motd = [\"override\"] }}\n");
    plugin(manifest(id, &m), move |input| {
        Ok(TickOutput {
            decided: on_ping(input, || vec![over("motd", text(text_))]),
            ..TickOutput::default()
        })
    })
    .0
}

async fn outcome(order: [&'static str; 2]) -> (String, Vec<String>) {
    let settings = EventSettings {
        rank: vec!["t:a".parse().unwrap(), "t:b".parse().unwrap()],
        ..EventSettings::default()
    };
    let slots = order
        .iter()
        .map(|id| contender(id, if *id == "t:a" { "from a" } else { "from b" }))
        .collect();
    let run = start_full(slots, Vec::new(), WorldSet::default(), 3, settings);
    let motd = ping(&run.link).await.motd.unwrap().to_plain();
    let mut lines: Vec<String> = run
        .kernel
        .stats()
        .inspector()
        .unwrap()
        .records()
        .iter()
        .filter_map(|r| {
            let d = r.get("decision")?;
            Some(format!(
                "{} {} {} {} {}",
                d["plugin"], d["field"], d["kind"], d["outcome"], d["why"]
            ))
        })
        .collect();
    lines.sort();
    lines.dedup();
    run.kernel.shutdown();
    (motd, lines)
}

#[tokio::test]
async fn load_order_changes_neither_the_status_nor_the_decisions() {
    let one = outcome(["t:a", "t:b"]).await;
    let two = outcome(["t:b", "t:a"]).await;
    assert_eq!(one.0, "from a");
    assert_eq!(one, two);
}

#[tokio::test]
async fn a_react_handler_sees_each_join_and_the_status_shows_the_count() {
    let joins = Arc::new(Mutex::new(0u32));
    let j = Arc::clone(&joins);
    let m = format!("[events.\"orewyn:player/join\"]\nreact = true\n{PING}sets = [\"motd\"]\n");
    let (slot, _) = plugin(manifest("t:counter", &m), move |input| {
        let mut n = j.lock().unwrap();
        *n += u32::try_from(input.react.len()).unwrap();
        let shown = format!("joins: {n}");
        Ok(TickOutput {
            decided: on_ping(input, || vec![set("motd", text(&shown))]),
            ..TickOutput::default()
        })
    });
    let run = start(vec![slot], 3);
    join(&run.link, "Alex");
    join(&run.link, "Bo");
    until(|| *joins.lock().unwrap() == 2).await;
    assert_eq!(ping(&run.link).await.motd.unwrap().to_plain(), "joins: 2");
    run.kernel.shutdown();
}
