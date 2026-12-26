//! Running the gate and the full suite.

use std::collections::BTreeMap;
use std::time::Instant;

use crate::tools::bench::analysis::{Analysis, analyse};
use crate::tools::bench::baseline::{Baseline, UnitCosts, commit, fingerprint, unit_costs};
use crate::tools::bench::curves_file::Curves;
use crate::tools::bench::error::BenchError;
use crate::tools::bench::gate::{Verdict, evaluate};
use crate::tools::bench::library::Library;
use crate::tools::bench::report;
use crate::tools::bench::runner::Runner;
use crate::tools::bench::scenario::Scenario;
use crate::tools::bench::suite::measure;

/// The result of a gate run.
#[derive(Debug, Default)]
pub struct GateRun {
    /// The verdict over all scenarios.
    pub verdict: Verdict,
    /// The analysis of each scenario, as finally measured.
    pub analyses: Vec<Analysis>,
    /// How long the gate took, in seconds, without the build.
    pub seconds: f64,
}

/// Measures `scenario` with one repeat; if that finds a failure, again with
/// all its repeats, and the verdict of the second measurement counts.
///
/// # Errors
///
/// Fails if a run cannot be made.
pub async fn check_scenario(
    runner: &Runner,
    lib: &Library,
    scenario: &Scenario,
    curves: &Curves,
    baseline: Option<&BTreeMap<String, f64>>,
) -> Result<(Analysis, Verdict), BenchError> {
    let mut quick = scenario.clone();
    quick.repeats = 1;
    let mut analysis = analyse(&quick, &measure(runner, lib, &quick).await?);
    let mut verdict = evaluate(&analysis, curves, baseline);
    if !verdict.passes() {
        // One repeat is noisy: a failure counts only when most repeats agree.
        for f in &verdict.failures {
            eprintln!(
                "gate: first pass: {f}; confirming with {} repeats",
                scenario.repeats
            );
        }
        analysis = analyse(scenario, &measure(runner, lib, scenario).await?);
        verdict = evaluate(&analysis, curves, baseline);
    }
    Ok((analysis, verdict))
}

/// Runs the gate over every scenario that `bench/curves.toml` lists.
///
/// # Errors
///
/// Fails if a run cannot be made.
pub async fn run_gate(
    runner: &Runner,
    lib: &Library,
    curves: &Curves,
    baseline: Option<&Baseline>,
) -> Result<GateRun, BenchError> {
    let started = Instant::now();
    let mut out = GateRun::default();
    if baseline.is_none() {
        out.verdict.notes.push(format!(
            "no baseline for this machine ({}): only the curve classes and the codecs are checked; \
             run `cargo xtask bench --accept` to make one",
            fingerprint()
        ));
    }
    for id in curves.scenario.keys() {
        let scenario = lib.scenario(id)?.for_gate();
        let base = baseline.and_then(|b| b.gate.get(id));
        let (analysis, verdict) = check_scenario(runner, lib, &scenario, curves, base).await?;
        eprintln!(
            "gate: {id}: {}",
            if verdict.passes() { "ok" } else { "NOT OK" }
        );
        out.verdict.failures.extend(verdict.failures);
        out.verdict.invalid.extend(verdict.invalid);
        out.analyses.push(analysis);
    }
    out.seconds = started.elapsed().as_secs_f64();
    Ok(out)
}

/// Runs every scenario at its full sizes and prints the curves. With
/// `gate`, a runner of the build that the gate measures, also runs the gate
/// sizes on it and returns the baseline.
///
/// # Errors
///
/// Fails if a run cannot be made.
pub async fn run_full(
    runner: &Runner,
    lib: &Library,
    gate_runner: Option<&Runner>,
) -> Result<(Option<Baseline>, Vec<Analysis>), BenchError> {
    let (mut full, mut gate): (UnitCosts, UnitCosts) = (BTreeMap::new(), BTreeMap::new());
    let mut analyses = Vec::new();
    // A speedup scenario has no unit costs to keep: `run` prints it.
    for (id, scenario) in lib.scenarios.iter().filter(|(_, s)| !s.speedup) {
        let runs = measure(runner, lib, scenario).await?;
        let a = analyse(scenario, &runs);
        report::write_json(&lib.root, &a, &runs)?;
        full.insert(id.clone(), unit_costs(&a));
        analyses.push(a);
        if let Some(gate_runner) = gate_runner {
            let gs = scenario.for_gate();
            gate.insert(
                id.clone(),
                unit_costs(&analyse(&gs, &measure(gate_runner, lib, &gs).await?)),
            );
        }
    }
    let baseline = gate_runner.map(|_| Baseline {
        machine: fingerprint(),
        commit: commit(&lib.root),
        gate,
        full,
    });
    Ok((baseline, analyses))
}
