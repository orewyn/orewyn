//! Bands, kinds, Modify, set operations and pipelines, seen by a client.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use common::{manifest, on_ping, op, over, ping, plugin, set, start, start_full, text};
use orewyn::kernel::events::wire::{Datum, Modifier, Op};
use orewyn::kernel::{EventSettings, PluginSlot, TickOutput};
use orewyn::model::{SampleEntry, WorldSet};
use orewyn::plugin::Band;

const PING: &str = "[events.\"orewyn:status/ping\"]\n";

fn setter(
    id: &str,
    band: &str,
    extra: &str,
    field: &'static str,
    value: &'static str,
) -> PluginSlot {
    let m = format!("band = \"{band}\"\n{PING}sets = [\"{field}\"]\n{extra}");
    plugin(manifest(id, &m), move |input| {
        Ok(TickOutput {
            decided: on_ping(input, || vec![set(field, text(value))]),
            ..TickOutput::default()
        })
    })
    .0
}

fn lines(run: &common::Running, why: &str) -> usize {
    run.kernel
        .stats()
        .inspector()
        .unwrap()
        .records()
        .iter()
        .filter(|r| r["decision"]["why"] == why)
        .count()
}

#[tokio::test]
async fn a_protection_value_beats_a_gameplay_value_until_the_config_moves_it() {
    let slots = || {
        vec![
            setter("t:guard", "protection", "", "motd", "guard"),
            setter("t:game", "gameplay", "", "motd", "game"),
        ]
    };
    let run = start(slots(), 3);
    assert_eq!(ping(&run.link).await.motd.unwrap().to_plain(), "guard");
    assert!(lines(&run, "lower-band") >= 1);
    run.kernel.shutdown();

    let mut settings = EventSettings::default();
    settings
        .bands
        .insert("t:game".parse().unwrap(), Band::Admin);
    let run = start_full(slots(), Vec::new(), WorldSet::default(), 3, settings);
    assert_eq!(ping(&run.link).await.motd.unwrap().to_plain(), "game");
    run.kernel.shutdown();
}

#[tokio::test]
async fn a_cosmetic_override_beats_an_admin_set() {
    let admin = plugin(
        manifest(
            "t:admin",
            &format!("band = \"admin\"\n{PING}sets = [\"max\"]\n"),
        ),
        |input| {
            Ok(TickOutput {
                decided: on_ping(input, || vec![set("max", Datum::Int(100))]),
                ..TickOutput::default()
            })
        },
    )
    .0;
    let cosmetic = plugin(
        manifest(
            "t:cosmetic",
            &format!("band = \"cosmetic\"\n{PING}decide = {{ max = [\"override\"] }}\n"),
        ),
        |input| {
            Ok(TickOutput {
                decided: on_ping(input, || vec![over("max", Datum::Int(5))]),
                ..TickOutput::default()
            })
        },
    )
    .0;
    let run = start(vec![admin, cosmetic], 3);
    assert_eq!(ping(&run.link).await.max, Some(5));
    run.kernel.shutdown();
}

fn modifier(id: &str, kind: &'static str, make: fn() -> Op) -> PluginSlot {
    let m = format!("{PING}decide = {{ max = [\"{kind}\"] }}\n");
    plugin(manifest(id, &m), move |input| {
        Ok(TickOutput {
            decided: on_ping(input, || vec![op("max", make())]),
            ..TickOutput::default()
        })
    })
    .0
}

async fn max_with(extra: Vec<PluginSlot>) -> Option<u32> {
    let mut slots = vec![
        modifier("t:plus", "modify", || Op::Modify(Modifier::Plus(5.0))),
        modifier("t:times", "modify", || Op::Modify(Modifier::Times(2.0))),
    ];
    slots.extend(extra);
    let run = start(slots, 3);
    let max = ping(&run.link).await.max;
    run.kernel.shutdown();
    max
}

#[tokio::test]
async fn modify_adds_then_multiplies_and_clamps() {
    assert_eq!(max_with(vec![]).await, Some(50));
    let clamp = modifier("t:clamp", "modify", || {
        Op::Modify(Modifier::Clamp(0.0, 40.0))
    });
    assert_eq!(max_with(vec![clamp]).await, Some(40));
    let base = modifier("t:base", "set", || Op::Set(Datum::Int(10)));
    assert_eq!(max_with(vec![base]).await, Some(30));
    let fixed = modifier("t:fixed", "override", || Op::Override(Datum::Int(7)));
    assert_eq!(max_with(vec![fixed]).await, Some(7));
}

#[tokio::test]
async fn two_overrides_of_one_value_agree() {
    let settings = EventSettings {
        rank: vec!["t:a".parse().unwrap(), "t:b".parse().unwrap()],
        ..EventSettings::default()
    };
    let one = |id: &str| {
        plugin(
            manifest(id, &format!("{PING}decide = {{ motd = [\"override\"] }}\n")),
            |input| {
                Ok(TickOutput {
                    decided: on_ping(input, || vec![over("motd", text("same"))]),
                    ..TickOutput::default()
                })
            },
        )
        .0
    };
    let run = start_full(
        vec![one("t:a"), one("t:b")],
        Vec::new(),
        WorldSet::default(),
        3,
        settings,
    );
    assert_eq!(ping(&run.link).await.motd.unwrap().to_plain(), "same");
    let agreed = run
        .kernel
        .stats()
        .inspector()
        .unwrap()
        .records()
        .iter()
        .filter(|r| r["decision"]["outcome"] == "agreed")
        .count();
    assert!(agreed >= 1);
    run.kernel.shutdown();
}

#[tokio::test]
async fn a_lower_band_remove_wins_over_an_add() {
    let entry = |n: &str| SampleEntry {
        name: n.to_owned(),
        uuid: uuid::Uuid::nil(),
    };
    let adder = plugin(
        manifest(
            "t:adder",
            &format!("band = \"protection\"\n{PING}sets = [\"sample\"]\n"),
        ),
        move |input| {
            Ok(TickOutput {
                decided: on_ping(input, || {
                    vec![
                        op("sample", Op::Add(Datum::Entry(entry("Alice")))),
                        op("sample", Op::Add(Datum::Entry(entry("Bob")))),
                    ]
                }),
                ..TickOutput::default()
            })
        },
    )
    .0;
    let remover = plugin(
        manifest(
            "t:remover",
            &format!("band = \"cosmetic\"\n{PING}decide = {{ sample = [\"remove\"] }}\n"),
        ),
        move |input| {
            Ok(TickOutput {
                decided: on_ping(input, || {
                    vec![op("sample", Op::Remove(Datum::Entry(entry("Bob"))))]
                }),
                ..TickOutput::default()
            })
        },
    )
    .0;
    let run = start(vec![adder, remover], 3);
    let sample = ping(&run.link).await.sample.unwrap();
    assert_eq!(
        sample.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        ["Alice"]
    );
    run.kernel.shutdown();
}
