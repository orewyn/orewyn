//! The script: what happens at each step, and the reload.

use crate::instance::Instance;
use crate::kernel::KernelStats;
use tokio::sync::mpsc;

use crate::tools::harness::client::{Command, Seen2, push, status};
use crate::tools::harness::clock::Grid;
use crate::tools::harness::package::{self, Staged};
use crate::tools::harness::scenario::{Action, Plan, Scripted};
use crate::tools::harness::wait;

/// Sends the `actions` of step `step` to the player `who`.
pub fn script_step(
    senders: &[(String, mpsc::UnboundedSender<Command>)],
    step: u64,
    who: &str,
    actions: &[Action],
) {
    for (_, tx) in senders.iter().filter(|(n, _)| n == who) {
        for a in actions {
            let _ = tx.send((step, a.clone()));
        }
    }
}

/// Lets the loop run to the first step from `from` with a console command, or without a stop. It
/// holds before that step, so that a command takes effect in the same tick on any machine.
pub fn hold_before_console(stats: &KernelStats, plan: &Plan, grid: Grid, from: u64) {
    let pace = stats.pace();
    let next = (plan.script.iter())
        .filter(|(at, what)| matches!(what, Scripted::Console(_)) && *at >= from)
        .map(|(at, _)| *at)
        .min()
        .filter(|at| *at <= plan.steps);
    match next {
        Some(at) => pace.hold_at_multiple(grid.before(at)),
        None => pace.release(),
    }
}

/// Writes the package under test again, changed by one custom section.
fn rewrite(staged: &Staged, step: u64) -> Result<(), String> {
    let Some((source, copy)) = &staged.under_test else {
        return Err("reload_at needs the plugin under test".to_owned());
    };
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    std::fs::write(copy, package::touched(&bytes, step)).map_err(|e| e.to_string())
}

/// What the step loop needs.
pub struct Steps<'a> {
    pub plan: &'a Plan,
    pub staged: &'a Staged,
    pub senders: &'a [(String, mpsc::UnboundedSender<Command>)],
    pub log: &'a Seen2,
    pub grid: Grid,
}

impl Steps<'_> {
    /// Plays every step, then waits for the last tick of the run.
    pub async fn play(&self, instance: &Instance) -> Result<(), String> {
        let stats = instance.kernel_stats();
        if let Some(at) = self.plan.reload_at {
            stats.pace().await_reload_before(self.grid.before(at) + 1);
        }
        for s in 1..=self.plan.steps {
            wait::until("the next step", || stats.ticks() >= self.grid.before(s)).await?;
            self.console(instance, s).await?;
            for (_, what) in self.plan.script.iter().filter(|(at, _)| *at == s) {
                match what {
                    Scripted::Act(who, action) => {
                        script_step(self.senders, s, who, std::slice::from_ref(action));
                    }
                    Scripted::Console(_) => {}
                    Scripted::Status => push(
                        self.log,
                        s,
                        "server",
                        "status",
                        status(instance.local_addr()).await?,
                    ),
                }
            }
            if self.plan.reload_at == Some(s) {
                self.reload(instance, s).await?;
            }
        }
        wait::until("the last tick", || stats.ticks() >= self.grid.end()).await
    }

    /// Runs the console commands of step `s` while the loop holds before it.
    async fn console(&self, instance: &Instance, s: u64) -> Result<(), String> {
        let lines: Vec<&String> = (self.plan.script.iter())
            .filter_map(|(at, what)| match what {
                Scripted::Console(line) if *at == s => Some(line),
                _ => None,
            })
            .collect();
        if lines.is_empty() {
            return Ok(());
        }
        let stats = instance.kernel_stats();
        wait::until("the tick loop to hold for the console", || {
            stats.pace().is_held()
        })
        .await?;
        #[cfg(test)]
        tokio::time::sleep(self.plan.lag).await;
        for line in lines {
            instance.command(line);
        }
        hold_before_console(&stats, self.plan, self.grid, s + 1);
        Ok(())
    }

    /// Reloads between the last tick before step `s` and its first, and fails when the
    /// instance did not take the new code.
    async fn reload(&self, instance: &Instance, s: u64) -> Result<(), String> {
        let stats = instance.kernel_stats();
        let pace = stats.pace();
        wait::until("the tick loop to hold for the reload", || pace.is_held()).await?;
        rewrite(self.staged, s)?;
        wait::until(
            "the reload (a reload that the host refuses is only logged)",
            || pace.reload_outcome().is_some(),
        )
        .await?;
        if let Some(Err(why)) = pace.reload_outcome() {
            return Err(format!(
                "the reload at step {s} was rolled back: {why}\n\
                 Check the `#[orewyn::restore]` method (docs/guides/sdk/reload.md)."
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_carries_the_step_that_scripts_it() {
        #[expect(
            clippy::disallowed_methods,
            reason = "a test sends a fixed number of actions"
        )]
        let (tx, mut rx) = mpsc::unbounded_channel();
        let senders = [("alice".to_owned(), tx)];
        script_step(&senders, 2, "alice", &[Action::ObserveBlock(1, 2, 3)]);
        assert!(matches!(
            rx.try_recv(),
            Ok((2, Action::ObserveBlock(1, 2, 3)))
        ));
    }
}
