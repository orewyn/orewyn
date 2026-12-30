//! Step 1 of a reload: look for changes once per `poll-ms`, and close a
//! reload set after `debounce-ms` without a new change.

use crate::plugin::logs;
use orewyn_model::clock::Clock;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};

use crate::kernel::reload::{Outcome, ReloadRequest};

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
    let time = &ctx.engine.time;
    let mut polled = time.now();
    while !stop.load(Ordering::Relaxed) {
        // `Reloader` unparks this thread to stop it.
        std::thread::park_timeout(wait(ctx, polled, changed_at));
        if time.since(polled) >= ctx.settings.poll {
            polled = time.now();
            let now = fingerprint(ctx.config_path.as_deref(), &dir);
            if now != seen {
                seen = now;
                tracing::info!(
                    file.path = %dir.display(),
                    "a change to the plugin files or the config was seen"
                );
                changed_at = Some(time.now());
            }
        }
        if changed_at.is_some_and(|t| time.since(t) >= ctx.settings.debounce) {
            changed_at = None;
            reload(ctx, &mut live, stop);
        }
    }
}

/// The time to the next poll or, if a change waits, to the end of its debounce.
fn wait(ctx: &Context, polled: Instant, changed_at: Option<Instant>) -> Duration {
    let poll = ctx
        .settings
        .poll
        .saturating_sub(ctx.engine.time.since(polled));
    let settle = changed_at.map(|t| {
        ctx.settings
            .debounce
            .saturating_sub(ctx.engine.time.since(t))
    });
    settle.map_or(poll, |s| s.min(poll))
}

/// Checks, builds and sends one reload set, and waits for the kernel's answer.
fn reload(ctx: &Context, live: &mut Live, stop: &AtomicBool) {
    let built = checks::read_inputs(ctx, live)
        .and_then(|i| checks::candidate(ctx, live, i))
        .and_then(|c| build::build(ctx, live, c));
    let built = match built {
        Ok(Some(b)) => b,
        Ok(None) => {
            tracing::info!("the files changed, but no plugin that runs is affected");
            return;
        }
        Err(why) => {
            let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
            tracing::error!(
                target: "orewyn::alert",
                { exception.message = %logs::cut(why) },
                "reload refused, nothing changed"
            );
            return;
        }
    };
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
    if applied(&answer, stop, &*ctx.engine.time) {
        *live = built.next;
    }
}

/// Waits for the kernel, however long it takes: the next set is a diff against what it
/// runs, so there is no next set before its answer. `false` when `stop` is set or the
/// kernel is gone.
fn applied(answer: &Receiver<Outcome>, stop: &AtomicBool, time: &dyn Clock) -> bool {
    let sent = time.now();
    let mut told = false;
    while !stop.load(Ordering::Relaxed) {
        match answer.recv_timeout(Duration::from_millis(100)) {
            Ok(outcome) => return outcome.is_ok(),
            Err(RecvTimeoutError::Disconnected) => return false,
            Err(RecvTimeoutError::Timeout) if !told && time.since(sent) >= LATE => {
                told = true;
                tracing::warn!("the kernel has not answered a reload, so the next one waits");
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    false
}
