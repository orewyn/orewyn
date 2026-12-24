//! Plugin-defined events: children, apply checks, react and generations.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use common::{decide_event, manifest, plugin, set, start_full, until};
use orewyn::kernel::events::wire::{Datum, Verdict};
use orewyn::kernel::{Command, EventSettings, TickOutput};
use orewyn::model::WorldSet;

/// The manifest body of a plugin that has a query, so it gets a system call,
/// and defines `event` with one integer field `count`.
fn defining(event: &str, check: &str, subscription: &str) -> String {
    format!(
        "[permissions]\nrequest = [\"host:players/read\"]\n\
         [queries.q]\nread = [\"host:player/profile\"]\n\
         {subscription}\n\
         [events.defines.\"{event}\"]\n\
         [events.defines.\"{event}\".field.count]\n\
         type = \"int\"\nmin = 0\nmax = 1000\nmerge = \"value\"\nkinds = [\"set\"]\ntimeout = \"open\"\n{check}"
    )
}

fn raise(event: &str, payload: u8) -> TickOutput {
    TickOutput {
        commands: vec![Command::Raise {
            event: event.to_owned(),
            payload: vec![payload],
        }],
        ..TickOutput::default()
    }
}

fn texts(run: &common::Running, needle: &str) -> Vec<String> {
    run.kernel
        .stats()
        .inspector()
        .unwrap()
        .records()
        .iter()
        .filter_map(|r| r["note"].as_str().map(str::to_owned))
        .filter(|n| n.contains(needle))
        .collect()
}

async fn chain(max_depth: u32) -> (u32, Vec<String>) {
    let applies = Arc::new(AtomicU32::new(0));
    let (count, once) = (Arc::clone(&applies), AtomicBool::new(false));
    let (slot, _) = plugin(
        manifest("t:chain", &defining("t:chain/step", "", "")),
        move |input| {
            if let Some(a) = &input.apply {
                count.fetch_add(1, Ordering::Relaxed);
                return Ok(raise(
                    "t:chain/step",
                    a.payload.first().copied().unwrap_or(0) + 1,
                ));
            }
            if input.decide.is_empty() && !once.swap(true, Ordering::Relaxed) {
                return Ok(raise("t:chain/step", 1));
            }
            Ok(TickOutput::default())
        },
    );
    let settings = EventSettings {
        max_child_depth: max_depth,
        ..EventSettings::default()
    };
    let run = start_full(vec![slot], Vec::new(), WorldSet::default(), 3, settings);
    until(|| applies.load(Ordering::Relaxed) >= max_depth).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let notes = texts(&run, "max-child-depth");
    run.kernel.shutdown();
    (applies.load(Ordering::Relaxed), notes)
}

#[tokio::test]
async fn a_chain_is_cut_at_the_depth_limit_and_the_parent_completes() {
    let (applied, notes) = chain(16).await;
    assert_eq!(applied, 16);
    assert!(
        notes
            .iter()
            .any(|n| n.contains("depth 17") && n.contains("t:chain/step")),
        "{notes:?}"
    );
    let (applied, notes) = chain(4).await;
    assert_eq!(applied, 4);
    assert!(notes.iter().any(|n| n.contains("depth 5")), "{notes:?}");
}

#[tokio::test]
async fn a_take_that_fails_its_check_at_apply_is_dropped() {
    let stock = Arc::new(AtomicU32::new(1));
    let (stock_in, once) = (Arc::clone(&stock), AtomicBool::new(false));
    let sub = "[events.\"t:shop/take\"]\nsets = [\"count\"]";
    let (slot, _) = plugin(
        manifest(
            "t:shop",
            &defining("t:shop/take", "check = \"stock\"\n", sub),
        ),
        move |input| {
            if let Some(a) = &input.apply {
                let _ = a;
                let left = stock_in.load(Ordering::Relaxed);
                if left == 0 {
                    return Ok(TickOutput {
                        verdict: Some(Verdict {
                            failed_check: Some("stock".to_owned()),
                        }),
                        ..TickOutput::default()
                    });
                }
                stock_in.store(left - 1, Ordering::Relaxed);
                return Ok(TickOutput {
                    verdict: Some(Verdict::default()),
                    ..TickOutput::default()
                });
            }
            if !input.decide.is_empty() {
                return Ok(TickOutput {
                    decided: decide_event(input, "t:shop/take", |_| {
                        vec![set("count", Datum::Int(1))]
                    }),
                    ..TickOutput::default()
                });
            }
            if !once.swap(true, Ordering::Relaxed) {
                let mut out = raise("t:shop/take", 1);
                out.commands.push(Command::Raise {
                    event: "t:shop/take".to_owned(),
                    payload: vec![2],
                });
                return Ok(out);
            }
            Ok(TickOutput::default())
        },
    );
    let run = start_full(
        vec![slot],
        Vec::new(),
        WorldSet::default(),
        3,
        EventSettings::default(),
    );
    until(|| stock.load(Ordering::Relaxed) == 0).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let dropped = run
        .kernel
        .stats()
        .inspector()
        .unwrap()
        .records()
        .iter()
        .filter(|r| r["decision"]["outcome"] == "dropped" && r["decision"]["why"] == "stock")
        .count();
    assert_eq!(
        dropped, 1,
        "the first take wins and the second is dropped at apply"
    );
    assert_eq!(stock.load(Ordering::Relaxed), 0);
    run.kernel.shutdown();
}

#[tokio::test]
async fn events_raised_in_react_without_end_defer_to_the_next_tick() {
    let reacts = Arc::new(AtomicU32::new(0));
    let (count, once) = (Arc::clone(&reacts), AtomicBool::new(false));
    let sub = "[events.\"t:loop/e\"]\nreact = true";
    let (slot, _) = plugin(
        manifest("t:loop", &defining("t:loop/e", "", sub)),
        move |input| {
            if !input.react.is_empty() {
                count.fetch_add(1, Ordering::Relaxed);
                return Ok(raise("t:loop/e", 1));
            }
            if input.apply.is_none() && !once.swap(true, Ordering::Relaxed) {
                return Ok(raise("t:loop/e", 1));
            }
            Ok(TickOutput::default())
        },
    );
    let run = start_full(
        vec![slot],
        Vec::new(),
        WorldSet::default(),
        3,
        EventSettings::default(),
    );
    until(|| reacts.load(Ordering::Relaxed) >= 40).await;
    assert!(!texts(&run, "deferred to the next tick").is_empty());
    assert!(
        run.kernel.stats().ticks() > 1,
        "the loop never stops the tick"
    );
    run.kernel.shutdown();
}

#[tokio::test]
async fn a_decide_call_cannot_raise_events() {
    let applies = Arc::new(AtomicU32::new(0));
    let (count, sub) = (
        Arc::clone(&applies),
        "[events.\"t:ro/e\"]\nsets = [\"count\"]",
    );
    let once = AtomicBool::new(false);
    let (slot, _) = plugin(
        manifest("t:ro", &defining("t:ro/e", "", sub)),
        move |input| {
            if input.apply.is_some() {
                count.fetch_add(1, Ordering::Relaxed);
            }
            if !input.decide.is_empty() {
                // A decide handler that tries to raise another event.
                let mut out = raise("t:ro/e", 9);
                out.decided = decide_event(input, "t:ro/e", |_| vec![set("count", Datum::Int(1))]);
                return Ok(out);
            }
            if input.apply.is_none() && !once.swap(true, Ordering::Relaxed) {
                return Ok(raise("t:ro/e", 1));
            }
            Ok(TickOutput::default())
        },
    );
    let run = start_full(
        vec![slot],
        Vec::new(),
        WorldSet::default(),
        3,
        EventSettings::default(),
    );
    until(|| applies.load(Ordering::Relaxed) >= 1).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(
        applies.load(Ordering::Relaxed),
        1,
        "the raise inside Decide had no effect"
    );
    run.kernel.shutdown();
}
