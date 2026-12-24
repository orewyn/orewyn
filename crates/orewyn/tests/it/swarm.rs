//! The swarm against an instance in this process: what its players observe.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use orewyn::tools::bench::{Scenario, Swarm};
use orewyn::tools::testclient::TestClient;

/// A scenario of one group.
fn scenario(
    behaviour: &str,
    count: &str,
    arrive: &str,
    ticks: u32,
    seed: u64,
    extra: &str,
) -> Scenario {
    Scenario::parse(&format!(
        "format = 1\nid = \"t:{behaviour}\"\nstressor = \"t\"\nunit = \"player\"\nseed = {seed}\n\
         sizes = [1]\ngate-sizes = [1]\nwarmup-ticks = 0\nticks = {ticks}\nrepeats = 1\n\
         [instance]\nconfig = \"x\"\n[[group]]\ncount = \"{count}\"\narrive = {arrive}\n\
         behaviour = \"{behaviour}\"\n{extra}\n"
    ))
    .unwrap()
}

const LIMITS: &str = "keep-alive-interval-ms = 1000\nmax-players = 5000\nmax-connections = 5000\nmax-connections-per-address = 5000\nmax-logins-per-address-per-minute = 100000\n";
const RAMP: &str = "{ pattern = \"ramp\", over-ticks = 20 }";

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sixty_four_idle_players_join_and_stay_for_200_ticks() {
    let instance = common::start(&format!("online-mode = false\n{LIMITS}")).await;
    let s = scenario("idle", "size", RAMP, 200, 1, "");
    let seen = Swarm::run(instance.local_addr(), &s, 64).await.unwrap();
    assert_eq!(seen.reached_play, 64, "{seen:?}");
    assert_eq!(seen.disconnected_count(), 0, "{:?}", seen.disconnected);
    assert!(seen.refused.is_empty() && seen.failed_players == 0);
    assert!(seen.keep_alives > 64, "keep-alives were answered");
    instance.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn churning_players_are_never_refused_and_the_player_count_returns_to_zero() {
    let instance = common::start(&format!("online-mode = false\n{LIMITS}")).await;
    let s = scenario("churn", "size", RAMP, 400, 1, "");
    let seen = Swarm::run(instance.local_addr(), &s, 16).await.unwrap();
    assert!(seen.refused.is_empty(), "{:?}", seen.refused);
    assert_eq!(seen.reached_play, 16);
    assert!(seen.left >= 16);
    // The players that were still in play when the run ended are gone.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = client.status().await.unwrap();
    assert_eq!(status["players"]["online"], 0, "{status}");
    instance.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn thirty_two_players_decode_and_encode_every_packet_again() {
    let instance = common::start(&format!("online-mode = false\n{LIMITS}")).await;
    let s = scenario("walker", "size", RAMP, 100, 1, "");
    let seen = Swarm::new()
        .verify_codecs(true)
        .run_with(
            instance.local_addr(),
            &s,
            &orewyn::tools::bench::builtin::behaviours(),
            32,
        )
        .await
        .unwrap();
    assert_eq!(seen.reached_play, 32);
    assert!(seen.codec_failures.is_empty(), "{:?}", seen.codec_failures);
    instance.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_seed_gives_one_schedule_and_another_seed_another() {
    let instance = common::start(&format!("online-mode = false\n{LIMITS}")).await;
    let jitter = "{ pattern = \"seeded-jitter\", window-ticks = 30 }";
    let run = |seed| {
        let s = scenario("walker", "size", jitter, 40, seed, "");
        let addr = instance.local_addr();
        async move { Swarm::run(addr, &s, 8).await.unwrap().schedule_hash }
    };
    let (a, b, c) = (run(1).await, run(1).await, run(2).await);
    assert_eq!(a, b);
    assert_ne!(a, c);
    instance.shutdown().await;
}

#[test]
fn a_swarm_on_one_worker_with_a_large_size_is_invalid_not_failed() {
    let instance_rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()
        .unwrap();
    let instance = instance_rt.block_on(common::start(&format!("online-mode = false\n{LIMITS}")));
    let addr = instance.local_addr();
    let swarm_rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let s = scenario(
        "chatty-packets",
        "size",
        "{ pattern = \"at-once\" }",
        60,
        1,
        "burst = 40",
    );
    let seen = swarm_rt.block_on(Swarm::run(addr, &s, 500)).unwrap();
    let why = seen.invalid().expect("the swarm was the bottleneck");
    assert!(why.contains("slip"), "{why}");
    instance_rt.block_on(instance.shutdown());
}
