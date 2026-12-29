//! The host contract `host:data-packs/manage`: a plugin switches and reloads the data packs
//! ([ADR-2267](../../../docs/adr/ADR-2267-plugins-reload-the-data-packs.md)).

use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use wasmtime::component::LinkerInstance;

use crate::kernel::{DataSet, Job, Swap, Worlds};
use crate::plugin::host::ctx::{Caller, Ctx};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::later;

/// What the instance does with the data packs.
pub trait PackReload: Send + Sync {
    /// The ID of each pack and whether it is on.
    ///
    /// # Errors
    ///
    /// The packs cannot be listed.
    fn packs(&self) -> Result<Vec<(String, bool)>, String>;

    /// Reads all again, with the packs `enabled` when a choice is made.
    ///
    /// # Errors
    ///
    /// The reload cannot be done as a whole.
    fn read(&self, enabled: Option<&[String]>) -> Result<Box<DataSet>, String>;
}

/// The reload of one instance, shared by all its plugins.
#[derive(Default)]
pub struct Reloading {
    /// Unset in a replay, which reads nothing again.
    reload: OnceLock<Arc<dyn PackReload>>,
    busy: Arc<AtomicBool>,
}

/// Frees the next reload when it is dropped.
struct Busy(Arc<AtomicBool>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl Reloading {
    /// Takes what reads the packs, once.
    pub(crate) fn set(&self, reload: Arc<dyn PackReload>) {
        let _ = self.reload.set(reload);
    }

    fn list(&self) -> Result<String, String> {
        let Some(reload) = self.reload.get() else {
            return Ok(String::new());
        };
        let mut out = String::new();
        for (id, on) in reload.packs()? {
            // Writing to a `String` cannot fail.
            let _ = writeln!(out, "{id}\t{on}");
        }
        Ok(out)
    }

    fn start(
        &self,
        worlds: &Arc<Worlds>,
        caller: &Caller,
        enabled: Option<Vec<String>>,
    ) -> Result<u64, String> {
        if self.busy.swap(true, Ordering::AcqRel) {
            return Err("a reload of the data packs is running".to_owned());
        }
        let busy = Busy(Arc::clone(&self.busy));
        let reply = later::open(worlds, caller, Job::Compute).map_err(|e| e.to_string())?;
        let ticket = reply.ticket;
        // ponytail: a replay does not read the packs again, so what differs after a reload
        // diverges. Upgrade path: record the choice and reload in the replay.
        let Some(reload) = self.reload.get().map(Arc::clone) else {
            return Ok(ticket);
        };
        let worlds = Arc::clone(worlds);
        let read = move || {
            let data = reload.read(enabled.as_deref());
            worlds.put_data_swap(Swap {
                reply: Box::new(reply),
                data,
                held: Box::new(busy),
            });
        };
        #[allow(
            clippy::disallowed_methods,
            reason = "a replay has no reload, so it never starts this thread"
        )]
        let thread = std::thread::Builder::new().name("orewyn-data-packs".to_owned());
        thread.spawn(read).map_err(|e| e.to_string())?;
        Ok(ticket)
    }
}

/// Defines `function` for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    reloading: &Arc<Reloading>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (reloading, worlds) = (Arc::clone(reloading), Arc::clone(worlds));
    match function {
        "list" => def.func_wrap(function, move |_, ()| {
            Ok((reloading.list().map_err(|e| failed(e).to_string()),))
        }),
        "reload" => def.func_wrap(function, move |cx, (enabled,): (Option<Vec<String>>,)| {
            let data = cx.data();
            let started = if data.deciding {
                Err("a decide handler cannot reload the data packs".to_owned())
            } else {
                reloading.start(&worlds, &data.caller, enabled)
            };
            Ok((started.map_err(|e| failed(e).to_string()),))
        }),
        _ => Err(wasmtime::Error::msg(bad(function).to_string())),
    }
}
