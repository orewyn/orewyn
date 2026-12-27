//! The script: what happens at each step, and the reload.

use crate::instance::Instance;
use crate::kernel::KernelStats;
use tokio::sync::mpsc;

use crate::tools::harness::client::{Command, Seen2, push, status};
use crate::tools::harness::clock::Grid;
use crate::tools::harness::package::{self, Staged};
use crate::tools::harness::scenario::{Action, Plan, Scripted};
use crate::tools::harness::wait;

/// Lets the loop run to the first step from `from` with a console command or an action of a
/// player, or without a stop. It holds before that step, so that either takes effect in the same
/// tick on any machine.
pub fn hold_before_script(stats: &KernelStats, plan: &Plan, grid: Grid, from: u64) {
    let pace = stats.pace();
    let next = (plan.script.iter())
        .filter(|(at, what)| !matches!(what, Scripted::Status) && *at >= from)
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
            self.script(instance, s).await?;
            for (_, what) in self.plan.script.iter().filter(|(at, _)| *at == s) {
                if matches!(what, Scripted::Status) {
                    let answer = status(instance.local_addr()).await?;
                    push(self.log, s, "server", "status", answer);
                }
            }
            if self.plan.reload_at == Some(s) {
                self.reload(instance, s).await?;
            }
        }
        wait::until("the last tick", || stats.ticks() >= self.grid.end()).await
    }

    /// Runs the console commands of step `s`, then has the players do its actions, one after
    /// another, all while the loop holds before it.
    async fn script(&self, instance: &Instance, s: u64) -> Result<(), String> {
        let now = || self.plan.script.iter().filter(move |(at, _)| *at == s);
        if now().all(|(_, what)| matches!(what, Scripted::Status)) {
            return Ok(());
        }
        let stats = instance.kernel_stats();
        wait::until("the tick loop to hold for the script", || {
            stats.pace().is_held()
        })
        .await?;
        #[cfg(test)]
        tokio::time::sleep(self.plan.lag).await;
        for (_, what) in now() {
            if let Scripted::Console(line) = what {
                instance.command(line);
            }
        }
        for (_, what) in now() {
            if let Scripted::Act(who, action) = what {
                self.act(instance, s, who, action).await?;
            }
        }
        hold_before_script(&stats, self.plan, self.grid, s + 1);
        Ok(())
    }

    /// Has the player `who` do `action`, and waits until the instance has queued it. A player
    /// who is gone does nothing.
    async fn act(
        &self,
        instance: &Instance,
        step: u64,
        who: &str,
        action: &Action,
    ) -> Result<(), String> {
        for (_, tx) in self.senders.iter().filter(|(n, _)| n == who) {
            let want = instance.barriers_queued() + 1;
            if tx.send((step, action.clone())).is_ok() {
                wait::until("a player to act", || {
                    instance.barriers_queued() >= want || tx.is_closed()
                })
                .await?;
            }
        }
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
