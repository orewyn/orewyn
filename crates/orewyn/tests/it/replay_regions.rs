//! A recording of regions replays with any worker count, and not with other region rules.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, region, stage};
use common::regions::{REGION_SCOPE, REGIONS, fly_to, with_workers};
use common::worlds::{join, seen};
use orewyn::instance::replay::{ReplayRunError, run};
use orewyn::kernel::replay::{ReplayFile, read};
use orewyn::model::Input;

fn table(path: &std::path::Path) -> String {
    format!(
        "[replay]\nrecord = true\npath = {:?}\nfull-outputs = true\n",
        path.display().to_string()
    )
}

/// Records Ann and Bob in two regions, Bob coming back to merge, at `workers`.
async fn record(path: &std::path::Path, workers: u32) -> (plugins::Dir, String, ReplayFile) {
    let dir = stage(&[(
        "orewyn_test_region_hooks",
        &[region("keeper", &["region"], "")],
    )])
    .set("test:region-keeper", REGION_SCOPE);
    let extra = format!("{}{}", with_workers(workers), table(path));
    let instance = plugins::start(&dir, &extra).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    fly_to(&mut bob, 600.0).await;
    let _ = seen(&mut bob, 300).await;
    for x in [500.0, 400.0, 300.0, 200.0] {
        fly_to(&mut bob, x).await;
        let _ = seen(&mut bob, 120).await;
    }
    let _ = seen(&mut ann, 400).await;
    instance.shutdown().await;
    let file = read(&std::fs::read(path).unwrap()).unwrap();
    (dir, extra, file)
}

#[tokio::test]
async fn a_recording_at_8_workers_replays_at_1_and_4_and_other_region_rules_are_refused() {
    let path = std::env::temp_dir().join(format!(
        "orewyn-test-{}-regions.orewynrpl",
        std::process::id()
    ));
    let (dir, extra, file) = record(&path, 8).await;
    assert!(
        file.ticks
            .iter()
            .any(|t| t.inputs.iter().any(|i| matches!(i, Input::Acted { .. })))
    );
    for workers in [1, 4, 8] {
        let text = extra.replace("workers = 8", &format!("workers = {workers}"));
        let outcome = run(&plugins::config(&dir, &text), &file, Vec::new(), false).unwrap();
        assert_eq!(outcome.divergence, None, "{workers} workers");
        assert_eq!(outcome.ticks, file.ticks.len());
    }
    let other = extra.replace("merge-buffer-sections = 1", "merge-buffer-sections = 2");
    match run(&plugins::config(&dir, &other), &file, Vec::new(), false) {
        Err(ReplayRunError::Differs(lines)) => {
            assert!(lines.iter().any(|l| l.contains("regions")), "{lines:?}");
        }
        other => panic!("expected a refusal naming the region rules, got {other:?}"),
    }
    let _ = REGIONS;
    let _ = std::fs::remove_file(path);
}
