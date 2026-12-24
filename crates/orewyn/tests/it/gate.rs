//! The benchmark gate: what it fails on, and what it leaves undecided.
//!
//! These tests start the real `orewyn` binary of this build as a child
//! process, as the gate does, so they need the `metrics` feature for the
//! counters (`cargo test --all-features`).
#![cfg(feature = "metrics")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use orewyn::tools::bench::analysis::{Analysis, analyse};
use orewyn::tools::bench::baseline::unit_costs;
use orewyn::tools::bench::curves_file::Curves;
use orewyn::tools::bench::gate::{Finding, evaluate};
use orewyn::tools::bench::gate_run::{check_scenario, run_gate};
use orewyn::tools::bench::library::Library;
use orewyn::tools::bench::runner::Runner;
use orewyn::tools::bench::scenario::Scenario;
use orewyn::tools::bench::suite::measure;
use tokio::sync::Mutex;

/// Every test here measures the machine, so they take turns: side by side, their instances
/// and swarms slow each other down, and the runs become invalid.
static MACHINE: Mutex<()> = Mutex::const_new(());

/// Measures until the measurement is valid. A machine that other work keeps busy gives an
/// invalid one, which the gate leaves undecided, so it says nothing about the build under test.
async fn valid(runner: &Runner, lib: &Library, scenario: &Scenario) -> Analysis {
    let mut why = Vec::new();
    for _ in 0..5 {
        let a = analyse(scenario, &measure(runner, lib, scenario).await.unwrap());
        if a.invalid.is_empty() {
            return a;
        }
        why = a.invalid;
    }
    panic!("no valid measurement in 5 attempts: {why:?}");
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn runner() -> Runner {
    Runner::with_binary(root(), PathBuf::from(env!("CARGO_BIN_EXE_orewyn")), true)
}

fn curves(ids: &[&str], class: &str) -> Curves {
    let mut text = String::from(
        "format = 1\n[margins]\ncounter = 2.0\nallocation = 25.0\ntime = 15.0\nmemory = 15.0\n",
    );
    for id in ids {
        let _ = writeln!(text, "[scenario.\"{id}\"]\ndefault = \"{class}\"");
    }
    Curves::parse(&text).unwrap()
}

fn gate_scenario(lib: &Library, id: &str) -> Scenario {
    lib.scenario(id).unwrap().for_gate()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_with_quadratic_work_fails_the_curve_check_and_the_report_names_it() {
    let _machine = MACHINE.lock().await;
    let lib = Library::load(&root()).unwrap();
    let mut scenario = gate_scenario(&lib, "core:query-rows");
    scenario.instance.plugins[0].id = "test:bench/quadratic-{i}".into();
    // Measure after the players arrived, so that every tick has all the rows.
    (scenario.warmup_ticks, scenario.ticks) = (25, 20);
    // Few rows: the swarm of a test build is slow, and with many players it falls behind on
    // its schedule, which makes the run invalid.
    scenario.sizes = vec![8, 16, 24];
    // The hard deadline is wall-clock time: a plugin that passes it traps and does no work. Give
    // the call the longest deadline that the config allows.
    scenario.instance.extra =
        Some("[plugin-limits]\nsoft-deadline-ms = 5\nhard-deadline-ms = 24".into());
    // The plugin's quadratic work is a count of bytes, so every valid measurement shows it. A
    // machine that is busy with other work can make a run invalid, which decides nothing:
    // measure again then, and only then.
    let limits = curves(&["core:query-rows"], "linear");
    let mut measured = None;
    let mut points = String::new();
    for _ in 0..3 {
        let (analysis, verdict) = check_scenario(&runner(), &lib, &scenario, &limits, None)
            .await
            .unwrap();
        // What was measured, so that a failure says why.
        for c in analysis.curves.iter().filter(|c| c.metric == "alloc-bytes") {
            let _ = write!(points, "{:?} {:?}; ", c.points, c.repeat_classes);
        }
        let decided = verdict.invalid.is_empty();
        measured = Some(verdict);
        if decided {
            break;
        }
    }
    let verdict = measured.unwrap();
    let curve = verdict.failures.iter().find_map(|f| match f {
        Finding::Curve {
            scenario,
            metric,
            exponent,
            ..
        } if metric == "alloc-bytes" => Some((scenario.clone(), metric.clone(), *exponent)),
        _ => None,
    });
    let (id, metric, exponent) =
        curve.unwrap_or_else(|| panic!("no curve failure in {verdict:?}; {points}"));
    assert_eq!(id, "core:query-rows");
    assert!(exponent > 1.5, "{metric} {exponent}");
    let text = verdict
        .failures
        .iter()
        .map(ToString::to_string)
        .collect::<String>();
    assert!(
        text.contains("core:query-rows") && text.contains(&format!("{exponent:.2}")),
        "{text}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_instance_that_answers_each_status_twice_fails_the_counter_check() {
    let _machine = MACHINE.lock().await;
    let lib = Library::load(&root()).unwrap();
    let scenario = gate_scenario(&lib, "core:status");
    let normal = valid(&runner(), &lib, &scenario).await;
    let baseline = unit_costs(&normal);
    let doubled = runner().env("OREWYN_TEST_DOUBLE_STATUS", "1");
    let worse = valid(&doubled, &lib, &scenario).await;
    let verdict = evaluate(
        &worse,
        &curves(&["core:status"], "quadratic"),
        Some(&baseline),
    );
    let rises = verdict.failures.iter().any(
        |f| matches!(f, Finding::Rise { metric, .. } if metric == "bytes-out" || metric == "packets-out"),
    );
    assert!(rises, "{:?}", verdict.failures);
    // The same build against its own baseline is clean.
    let same = evaluate(
        &normal,
        &curves(&["core:status"], "quadratic"),
        Some(&baseline),
    );
    // Only failures count: a run is invalid when the machine is too busy to
    // drive the load, which says nothing about the counters.
    assert!(same.failures.is_empty(), "{:?}", same.failures);
}

#[test]
fn a_swarm_on_one_worker_with_a_large_size_is_invalid_not_a_failure() {
    let _machine = MACHINE.blocking_lock();
    let lib = Library::load(&root()).unwrap();
    let mut scenario = lib.scenario("core:inbound-packets").unwrap().for_gate();
    scenario.group[0].count = orewyn::tools::bench::scenario::Count::Num(500);
    scenario.group[0].burst = Some(orewyn::tools::bench::scenario::Count::Num(40));
    scenario.sizes = vec![1];
    scenario.repeats = 1;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let runs = rt.block_on(measure(&runner(), &lib, &scenario)).unwrap();
    let verdict = evaluate(
        &analyse(&scenario, &runs),
        &curves(&["core:inbound-packets"], "linear"),
        None,
    );
    assert!(verdict.failures.is_empty(), "{:?}", verdict.failures);
    assert!(
        matches!(verdict.invalid.first(), Some(Finding::Invalid { .. })),
        "{verdict:?}"
    );
    assert!(!verdict.passes());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_baseline_the_gate_checks_the_curves_and_says_so() {
    let _machine = MACHINE.lock().await;
    let lib = Library::load(&root()).unwrap();
    let only = curves(&["core:status"], "quadratic");
    let run = run_gate(&runner(), &lib, &only, None).await.unwrap();
    assert!(run.verdict.passes(), "{:?}", run.verdict);
    assert!(
        run.verdict.notes.iter().any(|n| n.contains("no baseline")),
        "{:?}",
        run.verdict.notes
    );
    let _: BTreeMap<String, f64> = unit_costs(&run.analyses[0]);
}
