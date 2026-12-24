//! Running a scenario at all its sizes.

use crate::tools::bench::analysis::Runs;
use crate::tools::bench::error::BenchError;
use crate::tools::bench::library::Library;
use crate::tools::bench::runner::Runner;
use crate::tools::bench::scenario::Scenario;

/// Runs `scenario` at size 0 (the idle instance) and at each of its sizes,
/// `repeats` times each.
///
/// # Errors
///
/// Fails if a run cannot be made.
pub async fn measure(
    runner: &Runner,
    lib: &Library,
    scenario: &Scenario,
) -> Result<Runs, BenchError> {
    let mut runs = Runs::new();
    let sizes: Vec<u64> = std::iter::once(0)
        .chain(scenario.sizes.iter().copied())
        .collect();
    for size in sizes {
        for rep in 0..scenario.repeats {
            eprintln!(
                "  {} size {size} run {}/{}",
                scenario.id,
                rep + 1,
                scenario.repeats
            );
            let result = runner.run(lib, scenario, size).await?;
            runs.entry(size).or_default().push(result);
        }
    }
    Ok(runs)
}
