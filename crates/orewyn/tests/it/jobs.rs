//! `host:jobs` (ADR-0355): a plugin's long calculation runs beside the tick, in a copy that
//! sees no world, and a replay gives the same ticks.

use crate::common::clock;
use crate::common::clock::count_ticks;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::instance::replay::run;
use orewyn::kernel::replay::{MemorySink, RecordingRequest, read};

use crate::common::{logs, plugins};

async fn said(from: usize, what: &str) -> String {
    for _ in 0..600 {
        if let Some(line) = logs::lines()[from..].iter().find(|l| l.contains(what)) {
            return line.clone();
        }
        clock::sleep(Duration::from_millis(20)).await;
    }
    panic!("the log never said `{what}`: {:#?}", logs::lines());
}

#[tokio::test]
async fn a_job_runs_beside_the_tick_within_its_limits_and_replays() {
    logs::capture();
    let dir = plugins::package_of("orewyn_test_jobs");
    let config = plugins::config(&dir, "[plugin-limits]\njob-deadline-ms = 3000\n");
    let sink = MemorySink::new();
    let mut header = orewyn::instance::replay::header(&config);
    header.full = true;
    let recording = RecordingRequest {
        sink: Box::new(sink.writer()),
        header,
    };
    let instance = Instance::start_recorded(&config, Vec::new(), Some(recording))
        .await
        .inspect(count_ticks)
        .unwrap();
    let from = logs::lines().len();

    instance.command("crunch long");
    let line = said(from, "job long gave").await;
    let ticks: u64 = line
        .rsplit_once(" after ")
        .and_then(|(_, t)| t.split(' ').next()?.parse().ok())
        .unwrap_or_else(|| panic!("{line}"));
    // The call deadline is under half a tick: a job that held the tick would answer in the
    // next one.
    assert!(ticks > 1, "{line}");

    instance.command("crunch log");
    said(from, "a line from a job").await;
    said(from, "job log gave logged").await;

    for (what, answer) in [
        ("fresh", "job fresh gave 0 open"),
        ("forever", "job forever failed: "),
        ("world", "job world failed: "),
        ("memory", "job memory failed: "),
        ("nothing", "job nothing failed: no such work"),
    ] {
        instance.command(&format!("crunch {what}"));
        said(from, answer).await;
    }

    // Two threads and four open jobs: the fifth is refused.
    for _ in 0..5 {
        instance.command("crunch forever");
    }
    said(
        from,
        "job forever refused: a plugin has at most 4 jobs open",
    )
    .await;

    assert!(instance.kernel_stats().paused_plugins().is_empty());
    instance.shutdown().await;

    let file = read(&sink.bytes()).unwrap();
    let outcome = run(&config, &file, Vec::new(), true).unwrap();
    assert_eq!(outcome.divergence, None, "a replay runs no job");
}
