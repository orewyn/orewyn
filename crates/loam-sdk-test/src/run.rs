//! One run of a scenario at one scope.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use loam_config::Config;
use loam_kernel::replay::{MemorySink, RecordingRequest};
use loam_server::Instance;
use tokio::sync::mpsc;

use crate::client::{Seen2, Shared, player, push, status};
use crate::config::{self, ScopeKind};
use crate::observe::ObservationLog;
use crate::package::{self, Staged};
use crate::reports::{read_blocks, read_items};
use crate::scenario::{Action, Persona, Plan, Scripted};

/// Server ticks that one scenario step lasts.
const STEP_TICKS: u64 = 3;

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

async fn wait_ticks(instance: &Instance, target: u64) {
    let stats = instance.kernel_stats();
    for _ in 0..2000 {
        if stats.ticks() >= target {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Runs the plan once, with the plugins at `scope`.
///
/// # Errors
///
/// What went wrong with the instance or a player, as text.
pub async fn run(plan: &Plan, staged: &Staged, scope: ScopeKind) -> Result<RunResult, String> {
    let text = config::text(plan, &staged.dir, &staged.ids, &staged.test_ids, scope);
    write_operators(plan, &staged.dir)?;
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
    let (step, halt, log) = (
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicBool::new(false)),
        Seen2::default(),
    );
    let joined = Arc::new(AtomicU64::new(0));
    let shared = Shared {
        step: Arc::clone(&step),
        log: Arc::clone(&log),
        halt: Arc::clone(&halt),
        joined: Arc::clone(&joined),
        blocks: Arc::new(read_blocks(&config.data_dir)?),
        items: Arc::new(read_items(&config.data_dir)?),
        persona: Persona::default(),
    };
    let (senders, tasks) = spawn_players(plan, instance.local_addr(), &shared);
    for _ in 0..4000 {
        if joined.load(Ordering::Relaxed) >= plan.players.len() as u64 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    // The warm-up is not a whole number of steps: a plugin that acts a fixed number of ticks
    // after the join (the scoped template: 30) would otherwise land on a step boundary and
    // flip between two steps from run to run. Two extra ticks put it in the middle of a step.
    wait_ticks(
        &instance,
        instance.kernel_stats().ticks() + STEP_TICKS * 4 + 2,
    )
    .await;
    let first = instance.kernel_stats().ticks();
    for (n, positions) in crate::regions::placement(plan, scope) {
        script_step(&senders, &n, &positions);
    }
    let ctx = Steps {
        plan,
        staged,
        scope,
        senders: &senders,
        step: &step,
        log: &log,
        first,
    };
    ctx.play(&instance).await?;
    wait_ticks(&instance, first + (plan.steps + 2) * STEP_TICKS).await;
    halt.store(true, Ordering::Relaxed);
    for t in tasks {
        t.await.map_err(|e| e.to_string())??;
    }
    let disabled = instance.kernel_stats().disabled_plugins();
    instance.shutdown().await;
    let observed = log.lock().map(|l| l.clone()).unwrap_or_default();
    Ok(RunResult {
        log: ObservationLog::new(observed),
        replay: sink.bytes(),
        config: text,
        disabled,
    })
}

type Senders = Vec<(String, mpsc::UnboundedSender<Action>)>;
type Players = Vec<tokio::task::JoinHandle<Result<(), String>>>;

/// Starts the simulated players, each with its own persona.
#[expect(
    clippy::disallowed_methods,
    reason = "the scenario is the only sender and its length is fixed, so the queue has a bound"
)]
fn spawn_players(plan: &Plan, addr: std::net::SocketAddr, shared: &Shared) -> (Senders, Players) {
    let mut senders = Vec::new();
    let mut tasks = Vec::new();
    for name in &plan.players {
        let (tx, rx) = mpsc::unbounded_channel();
        senders.push((name.clone(), tx));
        let mut own = shared.clone();
        own.persona = plan.personas.get(name).cloned().unwrap_or_default();
        tasks.push(tokio::spawn(player(name.clone(), addr, own, rx)));
    }
    (senders, tasks)
}

/// The `ops.json` of the run: the players that the scenario made operators.
fn write_operators(plan: &Plan, dir: &std::path::Path) -> Result<(), String> {
    let ops: Vec<_> = plan
        .personas
        .iter()
        .filter(|(_, p)| p.operator > 0)
        .map(|(name, p)| {
            let uuid = loam_auth::offline_uuid(name).to_string();
            serde_json::json!({ "uuid": uuid, "name": name, "level": p.operator })
        })
        .collect();
    let path = dir.join(config::OPS_FILE);
    std::fs::write(path, serde_json::Value::Array(ops).to_string()).map_err(|e| e.to_string())
}

fn script_step(senders: &[(String, mpsc::UnboundedSender<Action>)], who: &str, actions: &[Action]) {
    for (name, tx) in senders.iter().filter(|(n, _)| n == who) {
        let _ = name;
        for a in actions {
            let _ = tx.send(a.clone());
        }
    }
}

/// Writes the package under test again, changed by one custom section.
fn reload(staged: &Staged, step: u64) -> Result<(), String> {
    let Some(path) = &staged.under_test else {
        return Err("reload_at needs the plugin under test".to_owned());
    };
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let target = std::fs::read_dir(&staged.dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name().is_some_and(|n| {
                n.to_string_lossy()
                    .ends_with(&*path.file_name().unwrap_or_default().to_string_lossy())
            })
        })
        .ok_or("the package under test is not staged")?;
    std::fs::write(target, package::touched(&bytes, step)).map_err(|e| e.to_string())
}

/// What the step loop needs.
struct Steps<'a> {
    plan: &'a Plan,
    staged: &'a Staged,
    scope: ScopeKind,
    senders: &'a [(String, mpsc::UnboundedSender<Action>)],
    step: &'a AtomicU64,
    log: &'a Seen2,
    first: u64,
}

impl Steps<'_> {
    async fn play(&self, instance: &Instance) -> Result<(), String> {
        let Self {
            plan,
            staged,
            scope,
            senders,
            step,
            log,
            first,
        } = *self;
        for s in 1..=plan.steps {
            step.store(s, Ordering::Relaxed);
            for (at, what) in plan.script.iter().filter(|(at, _)| *at == s) {
                let _ = at;
                match what {
                    Scripted::Act(who, action) => {
                        script_step(senders, who, std::slice::from_ref(action));
                    }
                    Scripted::Status => push(
                        log,
                        s,
                        "server",
                        "status",
                        status(instance.local_addr()).await?,
                    ),
                }
            }
            for (who, action) in crate::regions::moves(plan, scope, s) {
                script_step(senders, &who, &[action]);
            }
            if plan.reload_at == Some(s) {
                reload(staged, s)?;
            }
            wait_ticks(instance, first + s * STEP_TICKS).await;
        }
        Ok(())
    }
}
