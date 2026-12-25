//! Time and memory limits: a plugin that hangs, runs out of memory or
//! crashes costs a status answer, never a connected player.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::{Duration, Instant};

use common::plugins::{self, pings, stage};
use orewyn::tools::bench::{Behaviour, Scenario, Swarm};
use orewyn::tools::testclient::protocol::generated::types::Intent;
use orewyn::tools::testclient::{KeptAlive, LoginOutcome, TestClient};
use serde_json::Value;

// The timeout is long because a test does not read while it does other things, and these
// tests are about plugins, not about keep-alives.
const KEEP_ALIVE: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 20000\n";

async fn status(instance: &orewyn::instance::Instance) -> Value {
    let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
    c.status().await.unwrap()
}

async fn join(instance: &orewyn::instance::Instance) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login("Ann", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    client
}

async fn still_connected(client: &mut TestClient) {
    let kept = client
        .keep_alive_for(Duration::from_secs(1), true)
        .await
        .unwrap();
    assert!(matches!(kept, KeptAlive::Open(n) if n >= 3), "{kept:?}");
}

fn hang_and_max() -> plugins::Dir {
    stage(&[(
        "orewyn_test_behaviors",
        &[
            pings("test:hang", &["motd"], &[], ""),
            pings("test:fields/max", &["max"], &[], ""),
        ],
    )])
}

#[tokio::test]
async fn a_hanging_plugin_costs_one_answer_and_the_others_still_decide() {
    // The edge waits one tick, the hard deadline and 30 ms, then answers with the defaults.
    // The deadline counts sleeps of the epoch clock, so a busy machine stretches it past those
    // 30 ms. `raise-limits` makes the edge wait for the longest deadline a plugin may ask for.
    // This one asks for none, so the hang is still stopped at `HARD_DEADLINE`.
    let dir = hang_and_max().set("test:fields/max", "raise-limits = true");
    let instance = plugins::start(&dir, KEEP_ALIVE).await;
    let started = Instant::now();
    let s = status(&instance).await;
    let took = started.elapsed();
    assert!(
        took >= plugins::HARD_DEADLINE,
        "the hang did not run: {took:?}"
    );
    assert_eq!(s["description"]["text"], "An orewyn server");
    assert_eq!(s["players"]["max"], 42, "other plugins still decide");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_is_disabled_after_the_trap_limit_and_the_others_continue() {
    common::logs::capture();
    let instance = plugins::start(&hang_and_max(), KEEP_ALIVE).await;
    let mut player = join(&instance).await;
    for _ in 0..4 {
        status(&instance).await;
    }
    let off = instance.kernel_stats().disabled_plugins();
    assert_eq!(off.len(), 1, "{off:?}");
    assert_eq!(off[0].0, "test:hang");
    assert!(off[0].1.contains("traps"), "{off:?}");
    assert!(common::logs::has_line(&[
        "ERROR",
        "orewyn::alert",
        "test:hang",
        "plugin disabled"
    ]));
    let started = Instant::now();
    assert_eq!(status(&instance).await["players"]["max"], 42);
    assert!(started.elapsed() < Duration::from_millis(250));
    still_connected(&mut player).await;
    instance.shutdown().await;
}

#[test]
fn a_test_instance_gives_a_plugin_call_time_on_a_busy_machine() {
    let dir = stage(&[]);
    let deadline = |extra| plugins::config(&dir, extra).plugin_limits.hard_deadline;
    assert_eq!(deadline(""), plugins::HARD_DEADLINE);
    // A test about the deadline keeps the one it sets.
    let own = "[plugin-limits]\nsoft-deadline-ms = 1\nhard-deadline-ms = 2\n";
    assert_eq!(deadline(own), Duration::from_millis(2));
}

#[tokio::test]
async fn a_plugin_over_the_soft_deadline_but_under_the_hard_one_still_answers() {
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[pings("test:slow", &["motd"], &[], "")],
    )]);
    let mut config = plugins::config(&dir, "[plugin-limits]\nsoft-deadline-ms = 1\n");
    // Longer than a config file allows: the hard deadline is wall-clock time, and no load on
    // the test machine may turn this slow answer into a trap.
    config.plugin_limits.hard_deadline = Duration::from_secs(10);
    let instance = orewyn::instance::Instance::start(&config).await.unwrap();
    let s = status(&instance).await;
    assert_eq!(
        s["description"]["text"], "slow but done",
        "the decision counts"
    );
    let inspector = instance.kernel_stats().inspector().unwrap();
    let records = inspector.records();
    assert!(
        records.iter().any(
            |r| r["decision"]["plugin"] == "test:slow" && r["decision"]["outcome"] == "overran"
        ),
        "{records:?}"
    );
    assert!(instance.kernel_stats().disabled_plugins().is_empty());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_gets_the_deadline_it_asks_for_only_with_raise_limits() {
    let slow = pings("test:slow", &["motd"], &[], "");
    let slow = format!("{slow}\n[limits]\nhard-deadline-ms = 1000\n");
    let dir = stage(&[("orewyn_test_behaviors", &[slow])]);
    let short = "[plugin-limits]\nsoft-deadline-ms = 1\nhard-deadline-ms = 2\n";
    let allowed = dir.clone().set("test:slow", "raise-limits = true");
    for (dir, motd) in [(dir, "An orewyn server"), (allowed, "slow but done")] {
        let instance = plugins::start(&dir, short).await;
        assert_eq!(status(&instance).await["description"]["text"], motd);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_over_its_memory_limit_traps_and_the_instance_goes_on() {
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[
            pings("test:memory", &["motd"], &[], ""),
            pings("test:fields/max", &["max"], &[], ""),
        ],
    )]);
    let limits = "[plugin-limits]\nmemory-mib = 16\n";
    let instance = plugins::start(&dir, &format!("{KEEP_ALIVE}{limits}")).await;
    let mut player = join(&instance).await;
    let s = status(&instance).await;
    assert_eq!(s["description"]["text"], "An orewyn server");
    assert_eq!(s["players"]["max"], 42);
    still_connected(&mut player).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_trap_loses_the_plugins_memory_but_the_next_call_works() {
    // test:flaky traps only for protocol 5; a normal client is answered by
    // the new copy that follows the trap.
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[pings("test:flaky", &["motd"], &[], "")],
    )]);
    let instance = plugins::start(&dir, "").await;
    let mut odd = TestClient::connect(instance.local_addr()).await.unwrap();
    odd.handshake_as(5, Intent::Status).await.unwrap();
    odd.send_packet(
        &orewyn::tools::testclient::protocol::generated::status::serverbound::StatusRequest,
    )
    .await
    .unwrap();
    let _ = odd
        .recv_packet(
            "status",
            orewyn::tools::testclient::protocol::generated::status::Clientbound::decode,
        )
        .await
        .unwrap();
    assert_eq!(
        status(&instance).await["description"]["text"],
        "flaky is fine"
    );
    instance.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_flood_of_status_requests_gets_answers_and_keeps_players_connected() {
    // 300 at once is more than the status queue holds (256) and stays under what the
    // loopback accept queue of a small machine takes.
    let instance = plugins::start(
        &hang_and_max(),
        &format!("{KEEP_ALIVE}max-connections-per-address = 5000\nmax-connections = 5000\nmax-logins-per-address-per-minute = 100000\n"),
    )
    .await;
    let mut player = join(&instance).await;
    // 300 pings at once: a swarm player that is reset asks again, as a server list does.
    let ping_once =
        Behaviour::parse("format = 1\nid = \"ping-once\"\nsteps = [{ at = 0, do = \"ping\" }]")
            .unwrap();
    let flood = Scenario::parse(
        "format = 1\nid = \"t:flood\"\nstressor = \"status\"\nunit = \"ping\"\nseed = 1\n\
         sizes = [300]\ngate-sizes = [300]\nwarmup-ticks = 0\nticks = 1\nrepeats = 1\n\
         [instance]\nconfig = \"x\"\n[[group]]\ncount = \"size\"\n\
         arrive = { pattern = \"at-once\" }\nbehaviour = \"ping-once\"\n",
    )
    .unwrap();
    let behaviours = [(ping_once.id.clone(), ping_once)].into();
    // The player keeps answering during the flood, as a real client does. A
    // silent one is timed out when a loaded machine makes the flood slow.
    let done = std::cell::Cell::new(false);
    let swarm = Swarm::new();
    let (seen, ()) = tokio::join!(
        async {
            let seen = swarm
                .run_with(instance.local_addr(), &flood, &behaviours, 300)
                .await;
            done.set(true);
            seen.unwrap()
        },
        async {
            while !done.get() {
                let kept = player.keep_alive_for(Duration::from_millis(200), true);
                let kept = kept.await.unwrap();
                assert!(matches!(kept, KeptAlive::Open(_)), "{kept:?}");
            }
        }
    );
    assert_eq!(seen.status_ok, 300, "{:?}", seen.status_failed);
    still_connected(&mut player).await;
    instance.shutdown().await;
}
