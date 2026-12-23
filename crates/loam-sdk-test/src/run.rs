//! One run of a scenario at one scope.

use std::sync::Arc;
use std::time::Duration;

use loam_config::Config;
use loam_kernel::replay::{MemorySink, RecordingRequest};
use loam_server::Instance;

use crate::client::{Seen2, Shared};
use crate::config::{self, ScopeKind};
use crate::join;
use crate::observe::ObservationLog;
use crate::package::Staged;
use crate::reports::{read_blocks, read_items};
use crate::scenario::{Persona, Plan};
use crate::steps::{self, Steps};
use crate::wait;

/// What a run left behind.
pub struct RunResult {
    /// What the players saw.
    pub log: ObservationLog,
    /// The recording of the run, for `cargo loam test --replay`.
    pub replay: Vec<u8>,
    /// The config of the instance.
    pub config: String,
    /// Plugins that the host turned off during the run, with the reason (a trap, a deadline).
    pub disabled: Vec<(String, String)>,
}

/// How long a plugin call may take in a test. An instance allows under half a tick of wall-clock
/// time, which a busy machine with a debug host passes for plugins that do nothing wrong. A
/// plugin that never returns still traps.
const HARD_DEADLINE: Duration = Duration::from_millis(250);

/// Runs the plan once, with the plugins at `scope`.
///
/// # Errors
///
/// What went wrong with the instance or a player, as text.
pub async fn run(plan: &Plan, staged: &Staged, scope: ScopeKind) -> Result<RunResult, String> {
    let text = config::text(plan, &staged.dir, &staged.ids, &staged.test_ids, scope);
    write_operators(plan, &staged.dir)?;
    config::write_settings(&staged.dir, &plan.settings)?;
    let mut config = Config::from_toml(&text).map_err(|e| format!("the config of the run: {e}"))?;
    config.plugin_limits.hard_deadline = HARD_DEADLINE;
    let sink = MemorySink::new();
    let mut header = loam_server::replay::header(&config);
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
        items: Arc::new(read_items(&config.data_dir)?),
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
    for (who, actions) in crate::regions::placement(plan, scope) {
        steps::script_step(&players.senders, 0, &who, &actions);
    }
    let ctx = Steps {
        plan,
        staged,
        scope,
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
    let disabled = instance.kernel_stats().disabled_plugins();
    instance.shutdown().await;
    let observed = shared.log.lock().map(|l| l.clone()).unwrap_or_default();
    Ok(RunResult {
        log: ObservationLog::new(observed),
        replay: sink.bytes(),
        config: text,
        disabled,
    })
}

/// The `ops.json` of the run: the players that the scenario made operators.
fn write_operators(plan: &Plan, dir: &std::path::Path) -> Result<(), String> {
    let ops: Vec<_> = plan
        .personas
        .iter()
        .filter(|(_, p)| p.operator > 0)
        .map(|(name, p)| {
            let uuid = loam_net::auth::offline_uuid(name).to_string();
            serde_json::json!({ "uuid": uuid, "name": name, "level": p.operator })
        })
        .collect();
    let path = dir.join(config::OPS_FILE);
    std::fs::write(path, serde_json::Value::Array(ops).to_string()).map_err(|e| e.to_string())
}
