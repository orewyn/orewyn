//! Hot reload on the host side: watching, checking and building reload sets
//! off the tick thread ([ADR 0076](../../../docs/adr/0076-the-reload-trigger-and-reload-sets.md)).

mod build;
mod checks;
mod kinds;
mod live;
mod schema;
pub(crate) mod watch;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use orewyn_config::{PluginLimits, ReloadSettings};
use orewyn_contracts::Registry;
use orewyn_kernel::Worlds;
use orewyn_kernel::reload::{ReloadRequest, ReloadSender};
use orewyn_model::WorldSet;

use crate::engine::HostEngine;

pub(crate) use live::Live;

/// What the watcher needs from the host, fixed at the start.
pub(crate) struct Context {
    pub(crate) engine: Arc<HostEngine>,
    pub(crate) registry: Arc<Registry>,
    pub(crate) worlds: Arc<Worlds>,
    pub(crate) world_set: WorldSet,
    pub(crate) limits: PluginLimits,
    pub(crate) max_rounds: u32,
    pub(crate) settings: ReloadSettings,
    pub(crate) config_path: Option<PathBuf>,
    pub(crate) events: orewyn_config::EventSettings,
    pub(crate) tx: ReloadSender,
    pub(crate) services: Arc<crate::HostServices>,
    /// What the files looked like before the plugins were read.
    pub(crate) initial: watch::Fingerprint,
}

/// Builds and sends a recorded reload set, as a replay applies it.
pub(crate) fn apply_record(
    ctx: &Context,
    live: &mut Live,
    record: &orewyn_kernel::replay::ReloadRecord,
) -> Result<(), String> {
    let inputs = checks::inputs_from_record(live, ctx, record)?;
    let candidate = checks::candidate(ctx, live, inputs)?;
    let Some(built) = build::build(ctx, live, candidate)? else {
        return Ok(());
    };
    let (reply, _answer) = std::sync::mpsc::channel();
    ctx.tx
        .send(ReloadRequest {
            plan: built.plan,
            reply,
        })
        .map_err(|_| "the kernel is gone".to_string())?;
    *live = built.next;
    Ok(())
}

/// The watcher thread. It stops when dropped.
pub struct Reloader {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Reloader {
    pub(crate) fn spawn(ctx: Context, live: Live) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = orewyn_kernel::spawn_thread("orewyn-reload", move || {
            watch::run(&ctx, live, &flag);
        })?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for Reloader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}
