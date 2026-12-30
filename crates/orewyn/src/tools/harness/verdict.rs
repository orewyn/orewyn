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
    let without = Box::pin(run::run(&no_reload, staged)).await?;
    trapped(&without, staged, name)?;
    if plan.reload_at.is_some() {
        let reloaded = Box::pin(run::run(plan, staged)).await?;
        trapped(&reloaded, staged, name)?;
        let again = compare::save(name, "reload", &reloaded, staged);
        let first = compare::save(name, "no-reload", &without, staged);
        if let Some(m) = compare::reload_failure(&without, &reloaded, (&first, &again)) {
            return Err(m);
        }
    }
    Ok(without)
}

/// A plugin that trapped, even once, fails the test with the host's reason: a new copy
/// hides the trap from what players see.
fn trapped(run: &RunResult, staged: &Staged, test: &str) -> Result<(), String> {
    // A paused plugin first: it is the one that stopped running.
    let what = if let Some((plugin, traps)) = run.paused.first() {
        let first = run.trapped.iter().find(|(p, _)| p == plugin);
        let why = first.map_or(String::new(), |(_, why)| format!(", the first: {why}"));
        format!("the plugin {plugin} was paused during the run: {traps}{why}")
    } else if let Some((plugin, why)) = run.trapped.first() {
        format!("the plugin {plugin} trapped during the run: {why}")
    } else {
        return Ok(());
    };
    let replay = compare::save(test, "trap", run, staged);
    Err(format!(
        "{what}\nreplay it with: cargo orewyn test --replay {}",
        replay.display()
    ))
}
