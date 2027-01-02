//! Step 1 of a reload: look for changes once per `poll-ms`, and close a
//! reload set after `debounce-ms` without a new change.

use crate::plugin::logs;
use orewyn_model::clock::{Clock as _, SystemClock};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};

use crate::kernel::reload::{Change, Outcome, ReloadRequest};
use crate::plugin::host::status;

use super::{Context, Live, build, checks};

/// How long the kernel may take before the log says that it has not answered.
const LATE: Duration = Duration::from_secs(10);

/// Name, size and modification time of everything that can start a reload.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Fingerprint {
    files: BTreeMap<String, (u64, Option<SystemTime>)>,
    config: Option<(u64, Option<SystemTime>)>,
}

fn stat(path: &Path) -> Option<(u64, Option<SystemTime>)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()))
}

pub(crate) fn fingerprint(config: Option<&Path>, dir: &Path) -> Fingerprint {
    let mut f = Fingerprint::default();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        if path.extension().is_some_and(|x| x == "wasm")
            && let Some(s) = stat(&path)
        {
            f.files
                .insert(e.file_name().to_string_lossy().into_owned(), s);
        }
    }
    f.config = config.and_then(stat);
    f
}

/// The watcher loop. Returns when `stop` is set.
pub(crate) fn run(ctx: &Context, mut live: Live, stop: &AtomicBool) {
    if !ctx.settings.enabled {
        return;
    }
    let dir = live.settings.dir.clone();
    let mut seen = ctx.initial.clone();
    tracing::info!(
        file.path = %dir.display(),
        minecraft.operation.interval = ctx.settings.poll.as_secs_f64(),
        "watching the plugin directory and the config file for changes"
    );
    let mut changed_at = None;
    let mut polled = SystemClock.now();
    while !stop.load(Ordering::Relaxed) {
        // `Reloader` unparks this thread to stop it.
        std::thread::park_timeout(wait(ctx, polled, changed_at));
        if SystemClock.since(polled) >= ctx.settings.poll {
            polled = SystemClock.now();
            let now = fingerprint(ctx.config_path.as_deref(), &dir);
            if now != seen {
                seen = now;
                tracing::info!(
                    file.path = %dir.display(),
                    "a change to the plugin files or the config was seen"
                );
                changed_at = Some(SystemClock.now());
            }
        }
        if changed_at.is_some_and(|t| SystemClock.since(t) >= ctx.settings.debounce) {
            changed_at = None;
            reload(ctx, &mut live, stop);
        }
    }
}

/// The time to the next poll or, if a change waits, to the end of its debounce.
fn wait(ctx: &Context, polled: Instant, changed_at: Option<Instant>) -> Duration {
    let poll = ctx.settings.poll.saturating_sub(SystemClock.since(polled));
    let settle = changed_at.map(|t| ctx.settings.debounce.saturating_sub(SystemClock.since(t)));
    settle.map_or(poll, |s| s.min(poll))
}

/// Checks, builds and sends one reload set, and waits for the kernel's answer.
fn reload(ctx: &Context, live: &mut Live, stop: &AtomicBool) {
    let inputs = match checks::read_inputs(ctx, live) {
        Ok(inputs) => inputs,
        Err(why) => {
            // An error of the config quotes its lines, which may hold a secret.
            let told = why
                .starts_with(checks::BAD_CONFIG)
                .then(|| format!("{}; the log says why", checks::BAD_CONFIG));
            return refuse(ctx, &why, told);
        }
    };
    let built = checks::candidate(ctx, live, inputs).and_then(|c| {
        let plugins = status::of(&c.manifests, &c.graph, &c.inputs.settings);
        Ok((build::build(ctx, live, c)?, plugins))
    });
    let (built, plugins) = match built {
        Ok((Some(built), plugins)) => (built, plugins),
        Ok((None, plugins)) => {
            // A plugin that is off may have come, or asks for something else now.
            ctx.access.reload_plugins(plugins, &[], &[]);
            tracing::info!("the files changed, but no plugin that runs is affected");
            return;
        }
        Err(why) => return refuse(ctx, &why, None),
    };
    let reloaded: Vec<String> = built
        .plan
        .changes
        .iter()
        .map(|c| c.id().to_string())
        .collect();
    let moved: Vec<String> = built
        .plan
        .changes
        .iter()
        .filter(|c| matches!(c, Change::Add(_) | Change::Remove(_)))
        .map(|c| c.id().to_string())
        .collect();
    let (reply, answer) = std::sync::mpsc::channel();
    if ctx
        .tx
        .send(ReloadRequest {
            plan: built.plan,
            reply,
        })
        .is_err()
    {
        return;
    }
    match applied(&answer, stop) {
        Some(Ok(())) => {
            *live = built.next;
            ctx.access.reload_plugins(plugins, &reloaded, &moved);
        }
        // The kernel has logged it.
        Some(Err(why)) => ctx.access.refuse_plugin_reload(logs::cut(why)),
        None => {}
    }
}

/// Says in the log and to the management clients that a set was refused. `told` is what
/// the clients read, when it is not `why`.
fn refuse(ctx: &Context, why: &str, told: Option<String>) {
    let why = logs::cut(why.split_whitespace().collect::<Vec<_>>().join(" "));
    tracing::error!(
        target: "orewyn::alert",
        { exception.message = %why },
        "reload refused, nothing changed"
    );
    ctx.access.refuse_plugin_reload(told.unwrap_or(why));
}

/// Waits for the kernel, however long it takes: the next set is a diff against what it
/// runs, so there is no next set before its answer. `None` when `stop` is set or the
/// kernel is gone.
fn applied(answer: &Receiver<Outcome>, stop: &AtomicBool) -> Option<Outcome> {
    let sent = SystemClock.now();
    let mut told = false;
    while !stop.load(Ordering::Relaxed) {
        match answer.recv_timeout(Duration::from_millis(100)) {
            Ok(outcome) => return Some(outcome),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) if !told && SystemClock.since(sent) >= LATE => {
                told = true;
                tracing::warn!("the kernel has not answered a reload, so the next one waits");
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    None
}
