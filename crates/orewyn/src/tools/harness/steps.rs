//! The script: what happens at each step, and the reload.

use crate::kernel::KernelStats;

use crate::tools::harness::client::{push, status};
use crate::tools::harness::clock::Grid;
use crate::tools::harness::live::Live;
use crate::tools::harness::package::{self, Staged};
use crate::tools::harness::scenario::{Action, Plan, Scripted};
use crate::tools::harness::wait;

/// Lets the loop run to the first step from `from` that has a console command, an action or a
/// restart. It holds before that step, so that each takes effect in the same tick on any
/// machine. Without such a step it does not stop.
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

/// Has the loop wait for the reload set before step `from` or later.
fn await_reload(live: &Live, plan: &Plan, from: u64) {
    if let Some(at) = plan.reload_at.filter(|at| *at >= from) {
        let stats = live.instance.kernel_stats();
        stats.pace().await_reload_before(live.grid.before(at) + 1);
    }
}

/// What the step loop needs.
pub struct Steps<'a> {
    pub plan: &'a Plan,
    pub staged: &'a Staged,
}

impl Steps<'_> {
    /// Plays every step, then waits for the last tick of the run.
    pub async fn play(&self, mut live: Live) -> Result<Live, String> {
        await_reload(&live, self.plan, 1);
        for s in 1..=self.plan.steps {
            next_step(&live, s).await?;
            if self.at(s).any(|what| *what == Scripted::Restart) {
                live = live.restart(self.plan, s).await?;
                await_reload(&live, self.plan, s);
                next_step(&live, s).await?;
            }
            self.script(&mut live, s).await?;
            for what in self.at(s) {
                if *what == Scripted::Status {
                    let answer = status(live.instance.local_addr()).await?;
                    push(&live.shared.log, s, "server", "status", answer);
                }
            }
            if self.plan.reload_at == Some(s) {
                self.reload(&live, s).await?;
            }
        }
        let stats = live.instance.kernel_stats();
        let end = live.grid.end();
        wait::until("the last tick", || stats.ticks() >= end).await?;
        Ok(live)
    }

    /// What the script has for step `s`, in the order it was written.
    fn at(&self, s: u64) -> impl Iterator<Item = &Scripted> {
        let script = self.plan.script.iter();
        script.filter(move |(at, _)| *at == s).map(|(_, what)| what)
    }

    /// Runs the console commands of step `s`, then has the players do its actions, one after
    /// another, all while the loop holds before it. Those who join do so last and together,
    /// for a join runs a tick.
    async fn script(&self, live: &mut Live, s: u64) -> Result<(), String> {
        if self.at(s).all(|what| *what == Scripted::Status) {
            return Ok(());
        }
        let stats = live.instance.kernel_stats();
        wait::until("the tick loop to hold for the script", || {
            stats.pace().is_held()
        })
        .await?;
        #[cfg(test)]
        crate::clock::sleep(self.plan.lag).await;
        for what in self.at(s) {
            if let Scripted::Console(line) = what {
                live.instance.command(line);
            }
        }
        let mut joining: Vec<String> = Vec::new();
        self.joins_in_time(s)?;
        for what in self.at(s) {
            let Scripted::Act(who, action) = what else {
                continue;
            };
            if joining.contains(who) {
                return Err(format!(
                    "step {s}: `{who}` joins, so it can do {action:?} from the next step"
                ));
            }
            match action {
                Action::Join => joining.push(who.clone()),
                Action::Leave => live.leave(s, who).await?,
                _ => act(live, s, who, action).await?,
            }
        }
        if !joining.is_empty() {
            live.rejoin(self.plan, s, &joining).await?;
        }
        hold_before_script(&stats, self.plan, live.grid, s + 1);
        Ok(())
    }

    /// A join takes two ticks. With steps of one tick, the step after it is too early for
    /// the player to act.
    fn joins_in_time(&self, s: u64) -> Result<(), String> {
        if self.plan.step_ticks > 1 {
            return Ok(());
        }
        for what in self.at(s) {
            let Scripted::Act(who, Action::Join) = what else {
                continue;
            };
            let early = |next: &Scripted| matches!(next, Scripted::Act(n, _) if n == who);
            if self.at(s + 1).any(early) {
                return Err(format!(
                    "step {}: `{who}` still joins, so it can act from step {}",
                    s + 1,
                    s + 2
                ));
            }
        }
        Ok(())
    }

    /// Reloads between the last tick before step `s` and its first, and fails when the
    /// instance did not take the new code.
    async fn reload(&self, live: &Live, s: u64) -> Result<(), String> {
        let stats = live.instance.kernel_stats();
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

/// Waits for the last tick before step `s`.
async fn next_step(live: &Live, s: u64) -> Result<(), String> {
    let stats = live.instance.kernel_stats();
    let before = live.grid.before(s);
    wait::until("the next step", || stats.ticks() >= before).await
}

/// Has the player `who` do `action`, and waits until the instance has queued it. A player who is
/// gone does nothing.
async fn act(live: &Live, step: u64, who: &str, action: &Action) -> Result<(), String> {
    let instance = &live.instance;
    for (_, tx) in live.players.senders.iter().filter(|(n, _)| n == who) {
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
