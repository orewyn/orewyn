//! One run of a scenario.

use std::sync::Arc;
use std::time::Duration;

use crate::config::Config;
use crate::instance::Instance;
use crate::kernel::replay::{MemorySink, RecordingRequest};

use crate::tools::harness::client::{Seen2, Shared};
use crate::tools::harness::config;
use crate::tools::harness::data;
use crate::tools::harness::join;
use crate::tools::harness::observe::ObservationLog;
use crate::tools::harness::package::Staged;
use crate::tools::harness::reports::{read_blocks, read_registry};
use crate::tools::harness::scenario::{Persona, Plan};
use crate::tools::harness::steps::Steps;
use crate::tools::harness::wait;

/// What a run left behind.
pub struct RunResult {
    /// What the players saw.
    pub log: ObservationLog,
    /// The recording of the run, for `cargo orewyn test --replay`.
    pub replay: Vec<u8>,
    /// The config of the instance.
    pub config: String,
    /// Plugins that the host paused during the run for trapping (a bug, a deadline), with
    /// the reason.
    pub paused: Vec<(String, String)>,
    /// Plugins that trapped during the run, with the reason of the first trap.
    pub trapped: Vec<(String, String)>,
}

/// How long a plugin call can take in a test. An instance allows less than half a tick of
/// wall-clock time. Every trap fails a test, and a busy machine with a debug host is slow, so
/// this is far over what a call takes. A plugin that never returns still traps
/// ([ADR-0723](../../../../../docs/adr/ADR-0723-the-harness-runs-in-lockstep.md)).
const HARD_DEADLINE: Duration = Duration::from_secs(10);

/// Runs the plan once.
///
/// # Errors
///
/// What went wrong with the instance or a player, as text.
pub async fn run(plan: &Plan, staged: &Staged) -> Result<RunResult, String> {
    let data = data::folder(std::env::var_os("OREWYN_DATA_DIR"))?;
    let text = config::text(plan, &data, staged);
    // Each run starts with players who were never there and an empty database.
    forget(&staged.save)?;
    forget(&staged.database)?;
    std::fs::create_dir(&staged.database).map_err(|e| e.to_string())?;
    write_operators(plan, &staged.dir)?;
    config::write_settings(&staged.dir, &plan.settings)?;
    let mut config = Config::from_toml(&text).map_err(|e| format!("the config of the run: {e}"))?;
    // The tick waits for longer than any call may run, so that plugins run in step with it.
    config.plugin_limits.hard_deadline = 2 * HARD_DEADLINE;
    config.plugin_limits.hang_deadline = HARD_DEADLINE;
    // A test asserts what players see, not how long a reload takes (ADR-0700). The config
    // refuses a budget of a tick or more, so it is set here.
    config.reload.budget = Duration::MAX;
    // Only the join runs ticks, so that each run lets the players in at the same tick.
    config.regions.held_start = true;
    let sink = MemorySink::new();
    let mut header = crate::instance::replay::header(&config);
    header.full = true;
    let recording = RecordingRequest {
        sink: Box::new(sink.writer()),
        header,
    };
    let instance = Instance::start_recorded(&config, Vec::new(), Some(recording))
        .await
        .map_err(|e| format!("the instance did not start: {e:#}"))?;
    let shared = Shared {
        log: Seen2::default(),
        grid: Arc::default(),
        logged_in: Arc::default(),
        joined: Arc::default(),
        blocks: Arc::new(read_blocks(&config.data_dir)?),
        items: Arc::new(read_registry(&config.data_dir, "minecraft:item")?),
        kinds: Arc::new(read_registry(&config.data_dir, "minecraft:entity_type")?),
        persona: Persona::default(),
    };
    if let Some(step) = plan.reload_at {
        // The grid is not known before the join; the step loop arms the reload.
        if step == 0 || step > plan.steps {
            return Err(format!(
                "reload_at({step}) is outside the {} steps of the run",
                plan.steps
            ));
        }
    }
    let players = join::join(plan, &instance, &shared).await?;
    let ctx = Steps {
        plan,
        staged,
        senders: &players.senders,
        log: &shared.log,
        grid: players.grid,
    };
    ctx.play(&instance).await?;
    for task in players.tasks {
        let abort = task.abort_handle();
        wait::until("a player to see the end of the run", || abort.is_finished()).await?;
        task.await.map_err(|e| e.to_string())??;
    }
    let stats = instance.kernel_stats();
    let (paused, trapped) = (stats.pauses(), stats.traps());
    instance.shutdown().await;
    let observed = shared.log.lock().map(|l| l.clone()).unwrap_or_default();
    Ok(RunResult {
        log: ObservationLog::new(observed),
        replay: sink.bytes(),
        config: text,
        paused,
        trapped,
    })
}

/// Removes a folder that an earlier run of the scenario wrote.
fn forget(folder: &std::path::Path) -> Result<(), String> {
    match std::fs::remove_dir_all(folder) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {e}", folder.display()))
        }
        _ => Ok(()),
    }
}

/// The `ops.json` of the run: the players that the scenario made operators.
fn write_operators(plan: &Plan, dir: &std::path::Path) -> Result<(), String> {
    let ops: Vec<_> = plan
        .personas
        .iter()
        .filter(|(_, p)| p.operator > 0)
        .map(|(name, p)| {
            let uuid = crate::net::auth::offline_uuid(name).to_string();
            serde_json::json!({ "uuid": uuid, "name": name, "level": p.operator })
        })
        .collect();
    let path = dir.join(config::OPS_FILE);
    std::fs::write(path, serde_json::Value::Array(ops).to_string()).map_err(|e| e.to_string())
}
