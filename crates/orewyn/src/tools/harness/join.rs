//! Brings the players of a run into the world, all in one tick
//! ([ADR-0105](../../../docs/adr/ADR-0105-the-harness-files-observations-by-tick.md)).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::instance::Instance;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::tools::harness::client::{Command, Shared, player};
use crate::tools::harness::clock::{Grid, JOIN_PHASE};
use crate::tools::harness::scenario::Plan;
use crate::tools::harness::steps;
use crate::tools::harness::wait;

/// The players in the world.
pub struct Players {
    /// What each player is told to do, by name.
    pub senders: Vec<(String, mpsc::UnboundedSender<Command>)>,
    /// The client tasks.
    pub tasks: Vec<JoinHandle<Result<(), String>>>,
    /// The ticks of the steps.
    pub grid: Grid,
}

/// Lets the players in at the same tick of every run. The instance starts with no tick run. Each
/// player queues its login, one after another, and only then the loop runs, to tick
/// [`JOIN_PHASE`], where it holds. The players then reach play one after another, the loop goes
/// on, and the next tick takes them all. A join ends only then, because a client gets nothing of
/// the world before the kernel takes its player. The loop then holds before the first step with
/// a console command or an action ([`steps::hold_before_script`]).
///
/// # Errors
///
/// A player that does not log in or join.
#[expect(
    clippy::disallowed_methods,
    reason = "the scenario is the only sender and its length is fixed, so the queue has a bound"
)]
pub async fn join(plan: &Plan, instance: &Instance, shared: &Shared) -> Result<Players, String> {
    let stats = instance.kernel_stats();
    stats.pace().mark_ticks();
    let (mut senders, mut tasks, mut gates) = (Vec::new(), Vec::new(), Vec::new());
    for name in &plan.players {
        let (tx, rx) = mpsc::unbounded_channel();
        let (go, gate) = oneshot::channel();
        senders.push((name.clone(), tx));
        gates.push(go);
        let mut own = shared.clone();
        own.persona = plan.personas.get(name).cloned().unwrap_or_default();
        tasks.push(tokio::spawn(player(
            name.clone(),
            instance.local_addr(),
            own,
            gate,
            rx,
        )));
        let queued = tasks.len() as u64;
        wait::until("a player to log in", || instance.logins_queued() >= queued).await?;
    }
    #[cfg(test)]
    tokio::time::sleep(plan.lag).await;
    stats.pace().hold_at_multiple(JOIN_PHASE);
    // The loop may still say that it holds from before its first tick.
    wait::until("the tick loop to hold", || {
        stats.ticks() >= JOIN_PHASE && stats.pace().is_held()
    })
    .await?;
    count(&shared.logged_in, plan.players.len(), "a player to log in").await?;
    let grid = Grid::new(stats.ticks(), plan.steps);
    let _ = shared.grid.set(grid);
    let before = instance.joins_queued();
    for (queued, go) in (before + 1..).zip(gates) {
        let _ = go.send(());
        wait::until("a player to reach play", || {
            instance.joins_queued() >= queued
        })
        .await?;
    }
    steps::hold_before_script(&stats, plan, grid, 1);
    count(&shared.joined, plan.players.len(), "a player to join").await?;
    Ok(Players {
        senders,
        tasks,
        grid,
    })
}

async fn count(now: &AtomicU64, want: usize, what: &str) -> Result<(), String> {
    wait::until(what, || now.load(Ordering::Relaxed) >= want as u64).await
}
