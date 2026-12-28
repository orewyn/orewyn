//! Decisions, writes and traps with native plugins.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use common::{
    decided, join, manifest, motd, on_ping, op, ping, plugin, plugin_with_traps, request, start,
    until,
};
use orewyn_kernel::events::wire::{Datum, Op};
use orewyn_kernel::{PluginFault, TickOutput, WriteColumn};
use orewyn_model::model::SampleEntry;

#[tokio::test]
async fn decisions_apply_per_ping_and_undeclared_fields_are_ignored() {
    let (p, _) = plugin(
        manifest("t:a", "[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]"),
        |input| {
            let mut decision = motd("from a");
            decision.max = Some(1); // not declared: ignored
            Ok(TickOutput {
                decided: decided(input, |_| decision.clone()),
                ..TickOutput::default()
            })
        },
    );
    let run = start(vec![p], 3);
    let d = ping(&run.link).await;
    assert_eq!(d.motd.unwrap().to_plain(), "from a");
    assert_eq!(d.max, None);
    run.kernel.shutdown();
}

#[tokio::test]
async fn a_writer_defines_a_component_and_a_reader_sees_it() {
    let writer = "[permissions]\nrequest = [\"host:players/read\"]\n\
                  [components.\"a:count\"]\nsize = 4\n\
                  [queries.q]\nread = [\"host:player/profile\"]\nwrite = [\"a:count\"]\n";
    let (a, _) = plugin(manifest("a:writer", writer), |input| {
        let rows = input.queries[0].rows as usize;
        Ok(TickOutput {
            writes: vec![WriteColumn {
                query: "q".to_owned(),
                component: "a:count".to_owned(),
                data: 7u32.to_le_bytes().repeat(rows),
            }],
            ..TickOutput::default()
        })
    });
    let reader = "[queries.q]\nread = [\"a:count\"]\n\
                  [events.\"orewyn:status/ping\"]\nsets = [\"online\"]\n";
    let (b, _) = plugin(manifest("b:reader", reader), |input| {
        let n = input.queries[0].rows;
        Ok(TickOutput {
            decided: decided(input, |_| orewyn_model::model::StatusDecision {
                online: Some(n),
                ..Default::default()
            }),
            ..TickOutput::default()
        })
    });
    let run = start(vec![a, b], 3);
    join(&run.link, "Alex");
    join(&run.link, "Bo");
    let mut online = 0;
    for _ in 0..400 {
        online = ping(&run.link).await.online.unwrap_or(0);
        if online == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert_eq!(online, 2, "B reads the rows that A wrote");
    run.kernel.shutdown();
}

#[tokio::test]
async fn a_write_outside_the_query_is_refused() {
    let m = "[permissions]\nrequest = [\"host:players/read\"]\n\
             [components.\"a:mine\"]\nsize = 1\n\
             [components.\"a:other\"]\nsize = 1\n\
             [queries.q]\nread = [\"host:player/profile\"]\nwrite = [\"a:mine\"]\n\
             [events.\"orewyn:status/ping\"]\nsets = [\"online\"]\n";
    let (a, _) = plugin(manifest("a:p", m), |input| {
        let rows = input.queries[0].rows as usize;
        let write = |c: &str| WriteColumn {
            query: "q".to_owned(),
            component: c.to_owned(),
            data: vec![1; rows],
        };
        Ok(TickOutput {
            writes: vec![write("a:other")],
            decided: decided(input, |_| motd("x")),
            ..TickOutput::default()
        })
    });
    let reader =
        "[queries.q]\nread = [\"a:other\"]\n[events.\"orewyn:status/ping\"]\nsets = [\"online\"]\n";
    let (b, _) = plugin(manifest("b:r", reader), |input| {
        Ok(TickOutput {
            decided: decided(input, |_| orewyn_model::model::StatusDecision {
                online: Some(input.queries[0].rows),
                ..Default::default()
            }),
            ..TickOutput::default()
        })
    });
    let run = start(vec![a, b], 3);
    join(&run.link, "Alex");
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(
        ping(&run.link).await.online,
        Some(0),
        "a:other stayed empty"
    );
    run.kernel.shutdown();
}

#[tokio::test]
async fn a_plugin_that_keeps_trapping_is_paused_and_comes_back() {
    let trapping = "[provides]\n\"test:greeter/api\" = \"1\"\n\
                    [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";
    let dependent = "[requires]\n\"test:greeter/api\" = \"1\"\n\
                     [events.\"orewyn:status/ping\"]\nsets = [\"max\"]\n";
    let counter = Arc::new(AtomicU32::new(0));
    let bump = Arc::clone(&counter);
    let calls = Arc::new(AtomicU32::new(0));
    let called = Arc::clone(&calls);
    // The instance reports a trap each time it fails, as the host does.
    let (a, _) = plugin_with_traps(manifest("a:trap", trapping), counter, move |_| {
        called.fetch_add(1, Ordering::Relaxed);
        bump.fetch_add(1, Ordering::Relaxed);
        Err(PluginFault::Trap("deadline".to_owned()))
    });
    let (b, _) = plugin(manifest("b:dep", dependent), |input| {
        Ok(decide(input, |d| d.max = Some(5)))
    });
    let run = start(vec![a, b], 3);
    let stats = run.kernel.stats();
    for _ in 0..3 {
        ping(&run.link).await;
    }
    until(|| !stats.paused_plugins().is_empty()).await;
    assert_eq!(stats.paused_plugins()[0].0, "a:trap");
    assert_eq!(
        stats.pauses(),
        [("a:trap".to_owned(), "3 traps".to_owned())]
    );
    // While it is paused its decisions are missing, it is not called and its
    // dependent stays on.
    let before = calls.load(Ordering::Relaxed);
    let d = ping(&run.link).await;
    assert_eq!((d.motd, d.max), (None, Some(5)));
    assert_eq!(calls.load(Ordering::Relaxed), before);
    until(|| stats.paused_plugins().is_empty()).await;
    ping(&run.link).await;
    assert_eq!(calls.load(Ordering::Relaxed), before + 1, "it runs again");
    // The next trap pauses it at once.
    until(|| !stats.paused_plugins().is_empty()).await;
    run.kernel.shutdown();
}

#[tokio::test]
async fn the_events_of_a_pause_reach_the_plugin_when_it_runs_again() {
    let reacting = "[events.\"orewyn:status/ping\"]\nreact = true\n";
    let counter = Arc::new(AtomicU32::new(0));
    let bump = Arc::clone(&counter);
    let heard = Arc::new(AtomicU32::new(0));
    let got = Arc::clone(&heard);
    let (a, _) = plugin_with_traps(manifest("a:hears", reacting), counter, move |input| {
        let n = u32::try_from(input.react.len()).unwrap();
        // The first event traps it.
        if n > 0 && got.fetch_add(n, Ordering::Relaxed) == 0 {
            bump.fetch_add(1, Ordering::Relaxed);
            return Err(PluginFault::Trap("deadline".to_owned()));
        }
        Ok(TickOutput::default())
    });
    let run = start(vec![a], 1);
    let stats = run.kernel.stats();
    ping(&run.link).await;
    until(|| !stats.paused_plugins().is_empty()).await;
    ping(&run.link).await;
    ping(&run.link).await;
    assert_eq!(
        heard.load(Ordering::Relaxed),
        1,
        "nothing while it is paused"
    );
    until(|| heard.load(Ordering::Relaxed) == 3).await;
    run.kernel.shutdown();
}

fn decide(
    input: &orewyn_kernel::TickInput,
    set: impl Fn(&mut orewyn_model::model::StatusDecision),
) -> TickOutput {
    TickOutput {
        decided: decided(input, |_| {
            let mut d = orewyn_model::model::StatusDecision::default();
            set(&mut d);
            d
        }),
        ..TickOutput::default()
    }
}

#[tokio::test]
async fn a_sample_that_plugins_emptied_is_empty_not_the_default() {
    let entry = SampleEntry {
        name: "Alex".to_owned(),
        uuid: uuid::Uuid::nil(),
    };
    let gone = entry.clone();
    let (p, _) = plugin(
        manifest(
            "t:hider",
            "[events.\"orewyn:status/ping\"]\ndecide = { sample = [\"remove\"] }\n",
        ),
        move |input| {
            Ok(TickOutput {
                decided: on_ping(input, || {
                    vec![op("sample", Op::Remove(Datum::Entry(gone.clone())))]
                }),
                ..TickOutput::default()
            })
        },
    );
    let run = start(vec![p], 3);
    let mut asked = request();
    asked.defaults.sample = vec![entry];
    assert_eq!(run.link.status(asked).await.sample, Some(Vec::new()));
    run.kernel.shutdown();
}
