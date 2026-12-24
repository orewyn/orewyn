//! The runs of a scenario and what they must agree on.

use crate::tools::harness::compare;
use crate::tools::harness::config::ScopeKind;
use crate::tools::harness::package::Staged;
use crate::tools::harness::run::{self, RunResult};
use crate::tools::harness::scenario::Plan;

/// Runs the plan at instance scope, then at every declared scope and with the reload, as asked.
///
/// # Errors
///
/// The failure text of the first run that fails or differs.
pub async fn all_runs(
    plan: &Plan,
    every_scope: bool,
    staged: &Staged,
) -> Result<RunResult, String> {
    let name = &plan.name;
    let mut no_reload = plan.clone();
    no_reload.reload_at = None;
    let without = run::run(&no_reload, staged, ScopeKind::Instance).await?;
    trapped(&without, staged, name)?;
    if every_scope {
        scopes(&no_reload, staged, &without).await?;
    }
    if plan.reload_at.is_some() {
        let reloaded = run::run(plan, staged, ScopeKind::Instance).await?;
        trapped(&reloaded, staged, name)?;
        let again = compare::save(name, "reload", &reloaded, staged);
        let first = compare::save(name, "no-reload", &without, staged);
        if let Some(m) = compare::reload_failure(&without, &reloaded, (&first, &again)) {
            return Err(m);
        }
    }
    Ok(without)
}

async fn scopes(no_reload: &Plan, staged: &Staged, base: &RunResult) -> Result<(), String> {
    let name = &no_reload.name;
    for declared in &staged.declared {
        let scope = match declared.as_str() {
            "world" => ScopeKind::World,
            "region" => ScopeKind::Region,
            _ => continue,
        };
        let other = run::run(no_reload, staged, scope).await?;
        trapped(&other, staged, name)?;
        let replay = compare::save(name, scope.name(), &other, staged);
        let first = compare::save(name, "instance", base, staged);
        let ids = &staged.test_ids;
        if let Some(m) = compare::scope_failure(ids, scope, base, &other, (&first, &replay)) {
            return Err(m);
        }
    }
    Ok(())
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
