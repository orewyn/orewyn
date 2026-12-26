//! Deterministic replay: an instance records its ticks, and a headless run
//! of the same plugins gives the same output digest for every tick.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

mod world;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use common::plugins::{self, Dir, manifest, pings, stage};
use common::replays::{motd_plugin, traffic};
use orewyn::config::Config;
use orewyn::instance::replay::{ReplayRunError, run};
use orewyn::kernel::PluginInstance;
use orewyn::kernel::replay::{ReplayFile, read};
use orewyn::model::Input;
use orewyn::plugin::contracts::generated::test_greeter_api::{self, GreeterApi};
use orewyn::plugin::contracts::{ContractError, Handle};
use orewyn::plugin::host::{Idle, NativeContext, NativeFoundation};

/// Counts the calls of every provider in the process: a value that no input holds.
static CALLS: AtomicU32 = AtomicU32::new(0);

struct Counting;

impl GreeterApi for Counting {
    fn greet(&self, who: Handle, greeting: String) -> Result<String, ContractError> {
        Ok(format!("{greeting}, player {} (counted)", who.slot))
    }

    fn count(&self) -> Result<u32, ContractError> {
        Ok(CALLS.fetch_add(1, Ordering::Relaxed))
    }
}

struct CountingFoundation;

impl NativeFoundation for CountingFoundation {
    fn manifest(&self) -> &'static str {
        "id = \"test:counting-greeter\"\nversion = \"1.0.0\"\nkind = \"foundation\"\n\
         [provides]\n\"test:greeter/api\" = \"1.0.0\"\n"
    }

    fn start(self: Box<Self>, ctx: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        test_greeter_api::provide(&ctx.registry, ctx.plugin.as_str(), Arc::new(Counting))
            .map_err(|e| e.to_string())?;
        Ok(Box::new(Idle))
    }
}

fn recording_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "orewyn-test-{}-{name}.orewynrpl",
        std::process::id()
    ))
}

fn replay_table(path: &std::path::Path) -> String {
    format!(
        "[replay]\nrecord = true\npath = {:?}\nfull-outputs = true\n",
        path.display().to_string()
    )
}

async fn record(dir: &Dir, extra: &str, natives: Vec<Box<dyn NativeFoundation>>) -> ReplayFile {
    let instance = plugins::start_with(dir, extra, natives).await;
    traffic(instance.local_addr()).await;
    instance.shutdown().await;
    read(&std::fs::read(path_of(extra)).unwrap()).unwrap()
}

fn path_of(extra: &str) -> String {
    let line = extra.lines().find(|l| l.starts_with("path = ")).unwrap();
    line.trim_start_matches("path = ")
        .trim_matches('"')
        .to_owned()
}

fn first_tick_with(file: &ReplayFile, pred: impl Fn(&Input) -> bool) -> u64 {
    file.ticks
        .iter()
        .find(|t| t.inputs.iter().any(&pred))
        .map(|t| t.tick)
        .unwrap()
}

#[tokio::test]
async fn a_recording_replays_with_every_digest_equal_twice() {
    let dir = motd_plugin();
    let path = recording_path("equal");
    let extra = replay_table(&path);
    let file = record(&dir, &extra, Vec::new()).await;
    assert!(file.ticks.len() > 5);
    assert!(
        file.ticks
            .iter()
            .any(|t| t.inputs.iter().any(|i| matches!(i, Input::Status(_))))
    );
    assert!(
        file.ticks
            .iter()
            .any(|t| t.inputs.iter().any(|i| matches!(i, Input::Joined { .. })))
    );
    assert!(
        file.ticks
            .iter()
            .any(|t| t.inputs.iter().any(|i| matches!(i, Input::Left { .. })))
    );
    assert!(
        file.ticks
            .iter()
            .any(|t| t.inputs.iter().any(|i| matches!(i, Input::Login(_))))
    );
    let config = plugins::config(&dir, &extra);
    for _ in 0..2 {
        let outcome = run(&config, &file, Vec::new(), false).unwrap();
        assert_eq!(outcome.divergence, None);
        assert_eq!(outcome.ticks, file.ticks.len());
    }
    let _ = std::fs::remove_file(path);
}

/// The bits of a NaN are those of the processor, so the same machine gives them again
/// (ADR i1570).
#[tokio::test]
async fn a_plugin_that_makes_nan_values_replays() {
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[pings("test:nan", &["motd"], &[], "")],
    )]);
    let path = recording_path("nan");
    let extra = replay_table(&path);
    let file = record(&dir, &extra, Vec::new()).await;
    let outputs = format!("{:?}", file.ticks);
    assert!(outputs.contains("true 7ff8") || outputs.contains("true fff8"));
    let outcome = run(&plugins::config(&dir, &extra), &file, Vec::new(), false).unwrap();
    assert_eq!(outcome.divergence, None);
    assert_eq!(outcome.ticks, file.ticks.len());
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn another_plugin_package_is_refused_by_name() {
    let dir = motd_plugin();
    let path = recording_path("package");
    let extra = replay_table(&path);
    let file = record(&dir, &extra, Vec::new()).await;
    let other = stage(&[
        (
            "orewyn_test_behaviors",
            &[pings("test:fields/motd", &["motd"], &[], "")],
        ),
        (
            "orewyn_test_worlds",
            &[manifest(
                "test:world-other",
                "[permissions]\nrequest = [\"host:log/write\"]\n",
            )],
        ),
    ]);
    let config = plugins::config(&other, &extra);
    match run(&config, &file, Vec::new(), false) {
        Err(ReplayRunError::Differs(lines)) => {
            let text = lines.join("\n");
            assert!(text.contains("orewyn_test_worlds"), "{text}");
        }
        other => panic!("expected a refusal naming the package, got {other:?}"),
    }
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn another_config_is_refused_by_name() {
    let dir = motd_plugin();
    let path = recording_path("config");
    let extra = replay_table(&path);
    let file = record(&dir, &extra, Vec::new()).await;
    let config = plugins::config(&dir, &format!("{extra}\n"));
    let mut changed: Config = config;
    changed.max_players = 99;
    match run(&changed, &file, Vec::new(), false) {
        Err(ReplayRunError::Differs(lines)) => {
            assert!(lines.iter().any(|l| l.contains("max-players")), "{lines:?}");
        }
        other => panic!("expected a refusal naming the config, got {other:?}"),
    }
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn another_hard_deadline_replays_the_same_recording() {
    let dir = motd_plugin();
    let path = recording_path("deadline");
    let extra = replay_table(&path);
    let file = record(&dir, &extra, Vec::new()).await;
    let mut changed = plugins::config(&dir, &format!("{extra}\n"));
    changed.plugin_limits.hard_deadline *= 4;
    let outcome = run(&changed, &file, Vec::new(), false);
    let outcome = outcome.expect("the replay runs");
    assert!(outcome.divergence.is_none(), "{:?}", outcome.divergence);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_value_that_no_input_holds_is_found_at_its_first_tick() {
    let (c, cm) = (
        "orewyn_test_greeter_consumer",
        vec![manifest(
            "test:consumer",
            "[requires]\n\"test:greeter/api\" = \"^1\"\n[permissions]\n\
             request = [\"host:log/write\", \"host:players/read\"]\n\
             [queries.players]\nread = [\"host:player/profile\"]\n\
             [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n",
        )],
    );
    let dir = stage(&[(c, &cm)]);
    let path = recording_path("counted");
    let extra = replay_table(&path);
    let natives = || -> Vec<Box<dyn NativeFoundation>> { vec![Box::new(CountingFoundation)] };
    let file = record(&dir, &extra, natives()).await;
    let first = first_tick_with(&file, |i| matches!(i, Input::Status(_)));
    let config = plugins::config(&dir, &extra);
    let outcome = run(&config, &file, natives(), true).unwrap();
    let d = outcome
        .divergence
        .expect("the counter moved on, so the replay differs");
    assert_eq!(d.tick, first);
    assert!(d.to_string().contains("tick"), "{d}");
    assert!(d.recorded_outputs.is_some() && d.replayed_outputs.is_some());
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_replay_gives_plugins_the_tick_time_that_was_recorded() {
    let dir = common::packages::package_of("orewyn_test_instance");
    let path = recording_path("tick-time");
    let extra = replay_table(&path);
    let file = record(&dir, &extra, Vec::new()).await;
    assert!(file.ticks.iter().any(|t| t.tick_micros > 0));
    let config = plugins::config(&dir, &extra);
    // The status answers hold the tick time, so a measured one would differ.
    let outcome = run(&config, &file, Vec::new(), false).unwrap();
    assert_eq!(outcome.divergence, None);
    let _ = std::fs::remove_file(path);
}
