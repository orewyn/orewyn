//! How much faster each step of the tick gets with more workers.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::tools::bench::analysis::Runs;
use crate::tools::bench::error::BenchError;
use crate::tools::bench::library::Library;
use crate::tools::bench::runner::{RunResult, Runner};
use crate::tools::bench::scenario::Scenario;

/// A step that takes less than this on one worker, in ms a tick, has no speedup
/// worth printing: it is within the noise of the clock and the scheduler.
const NOISE_MS: f64 = 0.02;

/// The worker counts to run: the sizes of the scenario, with 0 as `cores`, each once.
#[must_use]
pub fn workers(sizes: &[u64], cores: u64) -> Vec<u64> {
    let resolved = sizes.iter().map(|&s| if s == 0 { cores } else { s });
    BTreeSet::from_iter(resolved).into_iter().collect()
}

/// Runs `scenario` once for each worker count and repeat.
///
/// # Errors
///
/// Fails if a run cannot be made.
pub async fn measure(
    runner: &Runner,
    lib: &Library,
    scenario: &Scenario,
) -> Result<Runs, BenchError> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    let mut runs = Runs::new();
    for size in workers(&scenario.sizes, cores) {
        for rep in 1..=scenario.repeats {
            eprintln!(
                "  {} on {size} workers, run {rep}/{}",
                scenario.id, scenario.repeats
            );
            let result = runner.run(lib, scenario, size).await?;
            runs.entry(size).or_default().push(result);
        }
    }
    Ok(runs)
}

/// The median over the repeats of each step's time.
fn medians(results: &[RunResult]) -> BTreeMap<&str, f64> {
    let mut all: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for (step, ms) in results.iter().flat_map(|r| &r.steps) {
        all.entry(step).or_default().push(*ms);
    }
    all.into_iter()
        .map(|(step, mut ms)| {
            ms.sort_by(f64::total_cmp);
            (step, ms.get(ms.len() / 2).copied().unwrap_or(0.0))
        })
        .collect()
}

/// The share of the work that stayed on one thread, from the speedup on `n`
/// workers (the Karp-Flatt metric).
#[must_use]
pub fn serial_share(speedup: f64, n: f64) -> f64 {
    ((1.0 / speedup - 1.0 / n) / (1.0 - 1.0 / n)).clamp(0.0, 1.0)
}

/// One row for the whole tick and for each step: its time on the fewest
/// workers, its speedup on each other count and the share that stays on one
/// thread on the most. The whole tick and the slowest steps come first.
#[must_use]
pub fn table(scenario: &str, runs: &Runs) -> String {
    let by_size: Vec<(u64, BTreeMap<&str, f64>)> =
        runs.iter().map(|(n, rs)| (*n, medians(rs))).collect();
    let mut out = format!("{scenario}  (speedup over 1 worker)\n");
    let Some(((first, base), more)) = by_size.split_first() else {
        return out;
    };
    let _ = write!(out, "{:<20} {:>10}", "step", "ms/tick");
    for (n, _) in more {
        let _ = write!(out, " {:>7}", format!("x{n}"));
    }
    out.push_str("  on one thread\n");
    let mut steps: Vec<(&str, f64)> = base.iter().map(|(s, ms)| (*s, *ms)).collect();
    steps.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (step, ms) in steps {
        let _ = write!(out, "{step:<20} {ms:>10.3}");
        let mut last = None;
        for (n, times) in more {
            let speedup = times
                .get(step)
                .filter(|t| ms >= NOISE_MS && **t > 0.0)
                .map(|t| ms / t);
            last = speedup.map(|s| serial_share(s, *n as f64 / *first as f64));
            let _ = write!(out, " {:>7}", number(speedup));
        }
        let share = last.map(|s| s * 100.0);
        let _ = writeln!(out, "  {:>12}%", number(share));
    }
    let mobs: Vec<String> = runs
        .values()
        .flatten()
        .map(|r| format!("{:.0}", r.metrics.get("mobs").copied().unwrap_or(0.0)))
        .collect();
    let _ = writeln!(out, "living mobs in each run: {}", mobs.join(" "));
    for r in runs.values().flatten() {
        if let Some(why) = &r.invalid {
            let _ = writeln!(out, "INVALID run on {} workers: {why}", r.size);
        }
    }
    out
}

fn number(v: Option<f64>) -> String {
    v.map_or_else(|| "-".to_owned(), |v| format!("{v:.2}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_cores_is_run_once() {
        assert_eq!(workers(&[1, 2, 4, 0], 4), [1, 2, 4]);
        assert_eq!(workers(&[1, 2, 4, 0], 16), [1, 2, 4, 16]);
    }

    #[test]
    fn the_serial_share_follows_the_speedup() {
        assert!((serial_share(4.0, 4.0)).abs() < 1e-9);
        assert!((serial_share(1.0, 4.0) - 1.0).abs() < 1e-9);
        // Half of the work serial: 1 / (0.5 + 0.5 / 4) = 1.6.
        assert!((serial_share(1.6, 4.0) - 0.5).abs() < 1e-9);
    }
}
