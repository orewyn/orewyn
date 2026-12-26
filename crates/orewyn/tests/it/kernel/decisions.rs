//! Decisions, writes and traps with native plugins.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use common::{
    decided, join, manifest, motd, on_ping, op, ping, plugin, plugin_with_traps, request, start,
    until,
};
use orewyn::kernel::events::wire::{Datum, Op};
use orewyn::kernel::{PluginFault, TickOutput, WriteColumn};
use orewyn::model::SampleEntry;
use orewyn::plugin::Manifest;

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
            decided: decided(input, |_| orewyn::model::StatusDecision {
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
            decided: decided(input, |_| orewyn::model::StatusDecision {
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
async fn traps_fail_open_then_disable_the_plugin_and_its_dependents() {
    let trapping = "[provides]\n\"test:greeter/api\" = \"1\"\n\
                    [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";
    let dependent = "[requires]\n\"test:greeter/api\" = \"1\"\n\
                     [events.\"orewyn:status/ping\"]\nsets = [\"max\"]\n";
    let fine = "[events.\"orewyn:status/ping\"]\nsets = [\"online\"]\n";
    let counter = Arc::new(AtomicU32::new(0));
    let bump = Arc::clone(&counter);
    // The instance reports a trap each time it fails, as the host does.
    let (a, _) = plugin_with_traps(manifest("a:trap", trapping), counter, move |_| {
        bump.fetch_add(1, Ordering::Relaxed);
        Err(PluginFault::Trap("deadline".to_owned()))
    });
    let (b, _) = plugin(manifest("b:dep", dependent), |input| {
        Ok(decide(input, |d| d.max = Some(5)))
    });
    let (c, _) = plugin(manifest("c:fine", fine), |input| {
        Ok(decide(input, |d| d.online = Some(3)))
    });
    let run = start(vec![a, b, c], 2);
    // While plugin A traps, its decisions are missing and the others still apply.
    let d = ping(&run.link).await;
    assert_eq!((d.motd, d.online), (None, Some(3)));
    let _second = ping(&run.link).await;
    let stats = run.kernel.stats();
    until(|| stats.disabled_plugins().len() == 2).await;
    let off: Vec<String> = stats
        .disabled_plugins()
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    assert_eq!(
        off,
        ["a:trap", "b:dep"],
        "the provider and its hard dependent"
    );
    let d = ping(&run.link).await;
    assert_eq!(
        (d.max, d.online),
        (None, Some(3)),
        "B's field is gone, C's stays"
    );
    run.kernel.shutdown();
}

fn decide(
    input: &orewyn::kernel::TickInput,
    set: impl Fn(&mut orewyn::model::StatusDecision),
) -> TickOutput {
    TickOutput {
        decided: decided(input, |_| {
            let mut d = orewyn::model::StatusDecision::default();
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

#[tokio::test]
async fn only_a_plugin_that_is_in_use_stays_on_after_many_traps() {
    // A claim on blocks is in use; a generator that no world takes is not.
    let claims = Manifest::parse(
        "id = \"a:claims\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
         [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\"]\n\
         [blocks]\n\"minecraft:wheat\" = [\"random-tick\"]\n",
    )
    .unwrap();
    let unused = Manifest::parse(
        "id = \"b:generator\"\nversion = \"1.0.0\"\nkind = [\"foundation\", \"extension\"]\n\
         [provides]\n\"orewyn:world-gen/api\" = \"0.2\"\n\
         [events.\"orewyn:status/ping\"]\nsets = [\"max\"]\n",
    )
    .unwrap();
    let trapping = |manifest| {
        let counter = Arc::new(AtomicU32::new(0));
        let bump = Arc::clone(&counter);
        plugin_with_traps(manifest, counter, move |_| {
            bump.fetch_add(1, Ordering::Relaxed);
            Err(PluginFault::Trap("deadline".to_owned()))
        })
        .0
    };
    let run = start(vec![trapping(claims), trapping(unused)], 3);
    let stats = run.kernel.stats();
    for _ in 0..100 {
        let _ = ping(&run.link).await;
    }
    until(|| !stats.failing_plugins().is_empty()).await;
    let off: Vec<String> = stats
        .disabled_plugins()
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    assert_eq!(off, ["b:generator"]);
    assert_eq!(
        stats.critical_plugins(),
        [("a:claims".to_owned(), "claims blocks".to_owned())]
    );
    assert_eq!(stats.failing_plugins()[0].0, "a:claims");
    run.kernel.shutdown();
}
