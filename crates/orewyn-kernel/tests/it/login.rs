//! Login and join events, seen by the edge.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

/// How long a test waits for what must come.
const PATIENCE: Duration = Duration::from_mins(1);

use common::{
    decide_event, join, join_rx, manifest, on_ping, op, ping, plugin, request, set, start,
    start_full, text, until,
};
use orewyn_kernel::events::wire::{Body, Op};
use orewyn_kernel::{EventSettings, PluginFault, PluginSlot, TickOutput};
use orewyn_model::model::{LoginDecision, LoginRequest, PlayerCommand, PlayerProfile, WorldSet};
use uuid::Uuid;

const LOGIN: &str = "[events.\"orewyn:player/login\"]\n";

fn request_for(name: &str, n: u128) -> LoginRequest {
    LoginRequest {
        profile: PlayerProfile {
            uuid: Uuid::from_u128(1000 + n),
            name: name.to_owned(),
        },
        connection: request().connection,
        cookies: Vec::new(),
    }
}

/// A plugin that refuses one name, with a reason, in a band.
fn ban(id: &str, band: &str, who: &'static str) -> PluginSlot {
    let m = format!("band = \"{band}\"\n{LOGIN}sets = [\"cancel\", \"reason\"]\n");
    plugin(manifest(id, &m), move |input| {
        Ok(TickOutput {
            decided: decide_event(input, "orewyn:player/login", |item| match &item.body {
                Body::Login(l) if l.profile.name == who => vec![
                    op("cancel", Op::Cancel),
                    set("reason", text("You are banned")),
                ],
                _ => Vec::new(),
            }),
            ..TickOutput::default()
        })
    })
    .0
}

fn allow(id: &str, who: &'static str) -> PluginSlot {
    let m = format!("band = \"admin\"\n{LOGIN}decide = {{ cancel = [\"allow\"] }}\n");
    plugin(manifest(id, &m), move |input| {
        Ok(TickOutput {
            decided: decide_event(input, "orewyn:player/login", |item| match &item.body {
                Body::Login(l) if l.profile.name == who => vec![op("cancel", Op::Allow)],
                _ => Vec::new(),
            }),
            ..TickOutput::default()
        })
    })
    .0
}

#[tokio::test]
async fn a_protection_veto_refuses_one_name_with_its_reason() {
    let run = start(vec![ban("t:ban", "protection", "Griefer")], 3);
    match run.link.login(request_for("Griefer", 1)).await {
        LoginDecision::Refuse(t) => assert_eq!(t.to_plain(), "You are banned"),
        LoginDecision::Allow | LoginDecision::Route(_) => panic!("the ban did not hold"),
    }
    assert_eq!(
        run.link.login(request_for("Alex", 2)).await,
        LoginDecision::Allow
    );
    run.kernel.shutdown();
}

#[tokio::test]
async fn an_admin_allow_lifts_a_protection_veto() {
    let run = start(
        vec![
            ban("t:ban", "protection", "Griefer"),
            allow("t:vip", "Griefer"),
        ],
        3,
    );
    assert_eq!(
        run.link.login(request_for("Griefer", 1)).await,
        LoginDecision::Allow
    );
    run.kernel.shutdown();
}

#[tokio::test]
async fn a_login_check_that_traps_fails_closed_and_the_ping_fails_open() {
    let m =
        format!("{LOGIN}sets = [\"cancel\"]\n[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n");
    let broken = plugin(manifest("t:loop", &m), |input| {
        if !input.decide.is_empty() {
            return Err(PluginFault::Trap("deadline".to_owned()));
        }
        Ok(TickOutput {
            decided: on_ping(input, || vec![set("motd", text("never"))]),
            ..TickOutput::default()
        })
    })
    .0;
    let run = start(vec![broken], 100);
    match run.link.login(request_for("Alex", 1)).await {
        LoginDecision::Refuse(t) => assert!(t.to_plain().contains("t:loop"), "{}", t.to_plain()),
        LoginDecision::Allow | LoginDecision::Route(_) => panic!("a failed check must refuse"),
    }
    assert!(
        ping(&run.link).await.motd.is_none(),
        "the ping shows the defaults"
    );
    run.kernel.shutdown();
}

#[tokio::test]
async fn the_last_seat_goes_to_one_of_two_logins() {
    let run = start(Vec::new(), 3);
    for i in 0..19 {
        join(&run.link, &format!("P{i}"));
    }
    until(|| run.kernel.stats().players() == 19).await;
    let (a, b) = tokio::join!(
        run.link.login(request_for("A", 1)),
        run.link.login(request_for("B", 2))
    );
    let allowed = [&a, &b]
        .iter()
        .filter(|d| ***d == LoginDecision::Allow)
        .count();
    assert_eq!(allowed, 1, "{a:?} {b:?}");
    run.kernel.shutdown();
}

fn header(id: &str, band: &str, prefix: &'static str) -> PluginSlot {
    let m =
        format!("band = \"{band}\"\n[events.\"orewyn:player/join\"]\nsets = [\"tab-header\"]\n");
    plugin(manifest(id, &m), move |input| {
        Ok(TickOutput {
            decided: decide_event(input, "orewyn:player/join", |_| {
                vec![op(
                    "tab-header",
                    Op::Transform(orewyn_kernel::events::wire::Step::Prefix(
                        orewyn_model::model::Text::plain(prefix),
                    )),
                )]
            }),
            ..TickOutput::default()
        })
    })
    .0
}

async fn header_text(settings: EventSettings) -> String {
    let slots = vec![
        header("t:one", "gameplay", "A"),
        header("t:two", "gameplay", "B"),
    ];
    let run = start_full(slots, WorldSet::default(), 3, settings);
    let (_, mut rx) = join_rx(&run.link, "Alex");
    let mut out = String::new();
    while let Some(cmd) = tokio::time::timeout(PATIENCE, rx.recv())
        .await
        .ok()
        .flatten()
    {
        if let PlayerCommand::TabList { header, .. } = cmd {
            out = header.to_plain();
            break;
        }
    }
    run.kernel.shutdown();
    out
}

#[tokio::test]
async fn pipeline_steps_compose_in_rank_order_inside_a_band() {
    let first = EventSettings {
        rank: vec!["t:one".parse().unwrap(), "t:two".parse().unwrap()],
        ..EventSettings::default()
    };
    let second = EventSettings {
        rank: vec!["t:two".parse().unwrap(), "t:one".parse().unwrap()],
        ..EventSettings::default()
    };
    let (a, b) = (header_text(first).await, header_text(second).await);
    assert_ne!(a, b);
    assert!(a == "AB" || a == "BA", "{a}");
}
