//! The runs of a scenario and what they must agree on.

use crate::tools::harness::compare;
use crate::tools::harness::package::Staged;
use crate::tools::harness::run::{self, RunResult};
use crate::tools::harness::scenario::Plan;

/// Runs the plan, then again with the reload, if it has one.
///
/// # Errors
///
/// The failure text of the first run that fails or differs.
pub async fn all_runs(plan: &Plan, staged: &Staged) -> Result<RunResult, String> {
    let name = &plan.name;
    let mut no_reload = plan.clone();
    no_reload.reload_at = None;
    let without = run::run(&no_reload, staged).await?;
    trapped(&without, staged, name)?;
    if plan.reload_at.is_some() {
        let reloaded = run::run(plan, staged).await?;
        trapped(&reloaded, staged, name)?;
        let again = compare::save(name, "reload", &reloaded, staged);
        let first = compare::save(name, "no-reload", &without, staged);
        if let Some(m) = compare::reload_failure(&without, &reloaded, (&first, &again)) {
            return Err(m);
        }
    }
    Ok(without)
}

/// A plugin that the host turned off fails the test with the host's reason.
fn trapped(run: &RunResult, staged: &Staged, test: &str) -> Result<(), String> {
    let Some((plugin, why)) = run.disabled.first() else {
        return Ok(());
    };
    let replay = compare::save(test, "trap", run, staged);
    Err(format!(
        "the plugin {plugin} was turned off during the run: {why}\nreplay: {}",
        replay.display()
    ))
}
