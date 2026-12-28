//! The instance of a run and its players: started, left, joined again and restarted.

use std::sync::Arc;

use crate::config::Config;
use crate::instance::Instance;
use crate::kernel::replay::{MemorySink, RecordingRequest};
use crate::net::auth::offline_uuid;

use crate::tools::harness::client::Shared;
use crate::tools::harness::clock::Grid;
use crate::tools::harness::join::{self, Players};
use crate::tools::harness::scenario::{Action, Plan};
use crate::tools::harness::wait;

/// The running instance of a run, and who is on it. A restart replaces the instance.
pub struct Live {
    pub config: Config,
    pub instance: Instance,
    /// The recording of this instance. `ponytail:` a failed run keeps only the replay of its
    /// last instance. Upgrade path: a replay for each instance.
    pub sink: MemorySink,
    pub shared: Shared,
    pub players: Players,
    pub grid: Grid,
    /// The plugins that the host paused, over all instances.
    pub paused: Vec<(String, String)>,
    /// The plugins that trapped, over all instances.
    pub trapped: Vec<(String, String)>,
}

impl Live {
    /// Starts the instance and lets the players of the plan in.
    pub async fn start(plan: &Plan, config: Config, shared: Shared) -> Result<Self, String> {
        let (instance, sink) = instance(&config).await?;
        let mut players = Players::default();
        let grid = join::join(plan, &instance, &shared, &mut players, &plan.players, 0).await?;
        Ok(Self {
            config,
            instance,
            sink,
            shared,
            players,
            grid,
            paused: Vec::new(),
            trapped: Vec::new(),
        })
    }

    /// Has the player `who` leave at `step`, and waits until the instance has queued that it
    /// left. A player who never came does nothing.
    pub async fn leave(&mut self, step: u64, who: &str) -> Result<(), String> {
        let Some(at) = self.players.senders.iter().position(|(n, _)| n == who) else {
            return Ok(());
        };
        let (_, tx) = self.players.senders.remove(at);
        // A player who was kicked has left already.
        let _ = tx.send((step, Action::Leave));
        let uuid = offline_uuid(who);
        wait::until("a player to leave", || self.instance.has_left(uuid)).await
    }

    /// Has `names` join again at `step`, after they left.
    pub async fn rejoin(&mut self, plan: &Plan, step: u64, names: &[String]) -> Result<(), String> {
        for who in names {
            self.leave(step, who).await?;
        }
        let Self {
            instance,
            shared,
            players,
            ..
        } = self;
        join::rejoin(plan, instance, shared, players, names).await
    }

    /// Stops the instance before step `step` and starts it again. The players leave first, so
    /// that it hears them go and saves them, and those who were there join the new one.
    pub async fn restart(mut self, plan: &Plan, step: u64) -> Result<Self, String> {
        let there = self.players.there();
        for who in &there {
            self.leave(step, who).await?;
        }
        let stats = self.instance.kernel_stats();
        let tick = stats.ticks() + 1;
        stats.pace().hold_at_multiple(tick);
        wait::until("the tick of the leaves", || {
            stats.ticks() >= tick && stats.pace().is_held()
        })
        .await?;
        self.note_traps();
        self.instance.shutdown().await;
        let (instance, sink) = instance(&self.config).await?;
        let shared = self.shared.restarted();
        let mut players = self.players;
        let grid = join::join(plan, &instance, &shared, &mut players, &there, step - 1).await?;
        Ok(Self {
            instance,
            sink,
            shared,
            players,
            grid,
            ..self
        })
    }

    /// Adds what this instance says of paused and trapped plugins.
    pub fn note_traps(&mut self) {
        let stats = self.instance.kernel_stats();
        self.paused.extend(stats.pauses());
        self.trapped.extend(stats.traps());
    }
}

/// Starts an instance that records what it does.
async fn instance(config: &Config) -> Result<(Instance, MemorySink), String> {
    let sink = MemorySink::new();
    let mut header = crate::instance::replay::header(config);
    header.full = true;
    let recording = RecordingRequest {
        sink: Box::new(sink.writer()),
        header,
    };
    let instance = Instance::start_recorded(config, Vec::new(), Some(recording))
        .await
        .map_err(|e| format!("the instance did not start: {e:#}"))?;
    Ok((instance, sink))
}

impl Shared {
    /// The same, for the players of a new instance.
    fn restarted(&self) -> Self {
        Self {
            grid: Arc::default(),
            logged_in: Arc::default(),
            joined: Arc::default(),
            ..self.clone()
        }
    }
}
