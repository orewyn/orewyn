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

/// The players of a run.
#[derive(Default)]
pub struct Players {
    /// What each player that was not told to leave is told to do, by name.
    pub senders: Vec<(String, mpsc::UnboundedSender<Command>)>,
    /// The client tasks, of those who left too.
    pub tasks: Vec<JoinHandle<Result<(), String>>>,
}

impl Players {
    /// The players who are in the world, in the order they came.
    pub fn there(&self) -> Vec<String> {
        let open = self.senders.iter().filter(|(_, tx)| !tx.is_closed());
        open.map(|(name, _)| name.clone()).collect()
    }
}

/// Lets the players in at the same tick of every run. The instance starts with no tick run. Each
/// player queues its login, one after another, and only then the loop runs, to tick
/// [`JOIN_PHASE`], where it holds. The players then reach play one after another, the loop goes
/// on, and the next tick takes them all. A join ends only then, because a client gets nothing of
/// the world before the kernel takes its player. The loop then holds before the first step with
/// a console command or an action ([`steps::hold_before_script`]).
///
/// `done` is the number of steps before a restart, or 0.
///
/// # Errors
///
/// A player that does not log in or join.
pub async fn join(
    plan: &Plan,
    instance: &Instance,
    shared: &Shared,
    players: &mut Players,
    names: &[String],
    done: u64,
) -> Result<Grid, String> {
    let stats = instance.kernel_stats();
    stats.pace().mark_ticks();
    let gates = connect(plan, instance, shared, players, names).await?;
    #[cfg(test)]
    crate::clock::sleep(plan.lag).await;
    stats.pace().hold_at_multiple(JOIN_PHASE);
    // The loop may still say that it holds from before its first tick.
    wait::until("the tick loop to hold", || {
        stats.ticks() >= JOIN_PHASE && stats.pace().is_held()
    })
    .await?;
    count(&shared.logged_in, names.len(), "a player to log in").await?;
    let grid = Grid::resumed(stats.ticks(), plan.steps, done).lasting(plan.step_ticks);
    let _ = shared.grid.set(grid);
    // What a restarted instance shows before the mark of its first tick is of its first step.
    enter(instance, gates, 0).await?;
    steps::hold_before_script(&stats, plan, grid, done + 1);
    count(&shared.joined, names.len(), "a player to join").await?;
    Ok(grid)
}

/// Lets `names` in while the loop holds before a step: one tick answers their logins, and the
/// tick after it takes them.
///
/// # Errors
///
/// A player that does not log in or reach play.
pub async fn rejoin(
    plan: &Plan,
    instance: &Instance,
    shared: &Shared,
    players: &mut Players,
    names: &[String],
) -> Result<(), String> {
    let stats = instance.kernel_stats();
    let logged_in = shared.logged_in.load(Ordering::Relaxed);
    let gates = connect(plan, instance, shared, players, names).await?;
    let tick = stats.ticks() + 1;
    stats.pace().hold_at_multiple(tick);
    wait::until("the tick of a login", || {
        stats.ticks() >= tick && stats.pace().is_held()
    })
    .await?;
    let want = usize::try_from(logged_in).unwrap_or(usize::MAX) + names.len();
    count(&shared.logged_in, want, "a player to log in").await?;
    enter(instance, gates, tick).await
}

/// Starts a client for each of `names`, and waits until each has queued its login.
#[expect(
    clippy::disallowed_methods,
    reason = "the scenario is the only sender and its length is fixed, so the queue has a bound"
)]
async fn connect(
    plan: &Plan,
    instance: &Instance,
    shared: &Shared,
    players: &mut Players,
    names: &[String],
) -> Result<Vec<oneshot::Sender<u64>>, String> {
    let mut gates = Vec::new();
    for name in names {
        let (tx, rx) = mpsc::unbounded_channel();
        let (go, gate) = oneshot::channel();
        players.senders.retain(|(n, _)| n != name);
        players.senders.push((name.clone(), tx));
        gates.push(go);
        let mut own = shared.clone();
        own.persona = plan.personas.get(name).cloned().unwrap_or_default();
        let queued = instance.logins_queued() + 1;
        players.tasks.push(tokio::spawn(player(
            name.clone(),
            instance.local_addr(),
            own,
            gate,
            rx,
        )));
        wait::until("a player to log in", || instance.logins_queued() >= queued).await?;
    }
    Ok(gates)
}

/// Lets the logged-in players reach play, one after another. `over` is the last tick that is over.
async fn enter(
    instance: &Instance,
    gates: Vec<oneshot::Sender<u64>>,
    over: u64,
) -> Result<(), String> {
    let before = instance.joins_queued();
    for (queued, go) in (before + 1..).zip(gates) {
        let _ = go.send(over);
        wait::until("a player to reach play", || {
            instance.joins_queued() >= queued
        })
        .await?;
    }
    Ok(())
}

async fn count(now: &AtomicU64, want: usize, what: &str) -> Result<(), String> {
    wait::until(what, || now.load(Ordering::Relaxed) >= want as u64).await
}
