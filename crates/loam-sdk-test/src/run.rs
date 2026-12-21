//! One run of a scenario at one scope.

use std::sync::Arc;

use loam_config::Config;
use loam_kernel::replay::{MemorySink, RecordingRequest};
use loam_server::Instance;

use crate::client::{Seen2, Shared};
use crate::config::{self, ScopeKind};
use crate::join;
use crate::observe::ObservationLog;
use crate::package::Staged;
use crate::scenario::Plan;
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

/// Runs the plan once, with the plugins at `scope`.
///
/// # Errors
///
/// What went wrong with the instance or a player, as text.
pub async fn run(plan: &Plan, staged: &Staged, scope: ScopeKind) -> Result<RunResult, String> {
    let text = config::text(plan, &staged.dir, &staged.ids, &staged.test_ids, scope);
    let config = Config::from_toml(&text).map_err(|e| format!("the config of the run: {e}"))?;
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
        step: Arc::default(),
        log: Seen2::default(),
        grid: Arc::default(),
        logged_in: Arc::default(),
        joined: Arc::default(),
        blocks: Arc::new(read_blocks(&config.data_dir)?),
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
        steps::script_step(&players.senders, &who, &actions);
    }
    let ctx = Steps {
        plan,
        staged,
        scope,
        senders: &players.senders,
        step: &shared.step,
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

/// The block states of the vanilla report (the first version under `data-dir`), to name what a
/// player observes.
fn read_blocks(data_dir: &std::path::Path) -> Result<loam_world::BlockRegistry, String> {
    let missing = || {
        format!(
            "{} has no `reports/blocks.json`; run `cargo xtask extract-data`",
            data_dir.display()
        )
    };
    let mut versions: Vec<_> = std::fs::read_dir(data_dir)
        .map_err(|_| missing())?
        .flatten()
        .map(|e| e.path().join("reports/blocks.json"))
        .filter(|p| p.exists())
        .collect();
    versions.sort();
    let path = versions.first().ok_or_else(missing)?;
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    loam_world::BlockRegistry::from_report(&text).map_err(|e| e.to_string())
}
