//! Spare copies of a world generator, so that the threads that call it do not wait for each
//! other ([ADR-0201](../../docs/adr/ADR-0201-a-generator-copy-for-each-worker.md)), and a tick that
//! calls the plugin does not wait for a chunk
//! ([ADR-0550](../../docs/adr/ADR-0550-chunks-are-made-beside-the-ticks.md)).
//!
//! Every function of `orewyn:world-gen/api`, `/structures` and `/tiles` is a pure
//! function of its arguments, so which copy answers cannot change an answer. A spare answers
//! every call of them, with the deadline of a job: a search or a spawn point can take seconds
//! ([ADR-0584](../../docs/adr/ADR-0584-plugin-generators-get-their-world-and-time.md)). There are never
//! more spares than calls that ran at the same time, which the counts of threads bound.
//! A plugin with state hooks keeps its one copy: a spare would not have its state.
//!
//! `ponytail:` a tick that calls such a plugin still waits for the chunk that its copy makes, at
//! most the hard deadline. Upgrade path: restore the last save into each spare.

use crate::plugin::logs::{self, Quote};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

use crate::plugin::contracts::generated::orewyn_world_gen_api as world_gen_api;
use crate::plugin::contracts::generated::orewyn_world_gen_structures as structures_api;
use crate::plugin::contracts::generated::orewyn_world_gen_tiles as tiles_api;
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::traps::Traps;
use crate::plugin::{Manifest, PluginId};

use crate::plugin::host::backoff::Backoff;
use crate::plugin::host::copy::{Copy, Shared};

/// The room that the engine keeps for spare copies: for each generator plugin one for each
/// thread that may call it, of the pool and beside the ticks.
pub(crate) fn room(
    manifests: &[Arc<Manifest>],
    enabled: &[PluginId],
    threads: &crate::config::RegionSettings,
) -> usize {
    let workers = match threads.workers {
        0 => thread::available_parallelism().map_or(1, usize::from),
        n => n as usize,
    };
    let beside = match threads.generation_threads {
        0 => workers,
        n => n as usize,
    };
    let generators = manifests
        .iter()
        .filter(|m| enabled.contains(&m.id) && m.provides.contains_key(world_gen_api::INFO.id))
        .count();
    // And one each for the tick and a search of a command or of a plugin beside it.
    generators * (workers + beside + 3)
}

#[derive(Default)]
struct State {
    /// The code to copy, with the limits of a job. `None`: the plugin takes no spares.
    code: Option<Arc<Shared>>,
    /// Each with the thread that it answered last.
    idle: Vec<(ThreadId, Copy)>,
    /// Holds back the next spare when one did not start.
    retry: Backoff,
}

/// Takes the spare that answered `thread` last, or else any. What a copy keeps of the chunks
/// that it made helps the next ones near them, and a thread stays with its tiles.
fn take<T>(idle: &mut Vec<(ThreadId, T)>, thread: ThreadId) -> Option<T> {
    let own = idle.iter().rposition(|(last, _)| *last == thread);
    let at = own.or_else(|| idle.len().checked_sub(1))?;
    Some(idle.swap_remove(at).1)
}

/// The spare copies of one plugin.
pub(crate) struct Spares {
    /// The trap count of the plugin, shared with its own copy.
    traps: Arc<Traps>,
    state: Mutex<State>,
}

impl Spares {
    pub(crate) fn new(traps: Arc<Traps>) -> Self {
        Self {
            traps,
            state: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the code of the plugin's own copy, at the start and after a reload, and drops the
    /// spares of the old code.
    pub(crate) fn follow(&self, own: &mut Copy) {
        let code = (!own.has_state()).then(|| own.shared.for_job(own.shared.linker.clone()));
        let old = std::mem::replace(
            &mut *self.lock(),
            State {
                code,
                idle: Vec::new(),
                retry: Backoff::default(),
            },
        );
        drop(old);
    }

    /// The plugin is off: no spare answers from here on.
    pub(crate) fn close(&self) {
        let old = std::mem::take(&mut *self.lock());
        drop(old);
    }

    /// Answers a call to a generator contract, all of whose functions are pure. `None`: the
    /// call is not one that a spare may answer.
    pub(crate) fn call(
        &self,
        contract: &str,
        version: &str,
        function: &str,
        args: &[Value],
    ) -> Option<Result<Value, ContractError>> {
        let pure = [world_gen_api::INFO, structures_api::INFO, tiles_api::INFO];
        if pure.iter().all(|info| contract != info.id) {
            return None;
        }
        let thread = thread::current().id();
        let (code, idle) = {
            let mut state = self.lock();
            let code = Arc::clone(state.code.as_ref()?);
            let idle = take(&mut state.idle, thread);
            if idle.is_none() && !state.retry.due(&*code.time) {
                return None;
            }
            (code, idle)
        };
        let copy = match idle {
            Some(copy) => Ok(copy),
            None => Copy::new(&code).inspect(|_| self.lock().retry.succeeded()),
        };
        let mut copy = match copy {
            Ok(copy) => copy,
            Err(why) => {
                tracing::error!(
                    plugin.id = %code.manifest.id,
                    exception.message = %logs::cut(why),
                    "a spare copy did not start"
                );
                self.lock().retry.failed(&*code.time);
                return None;
            }
        };
        let answer = copy.contract(contract, version, function, args);
        if let Err(ContractError::Trapped(why)) = &answer {
            self.traps.add(why);
            if let Some(why) = logs::quote(&code.manifest.id, Quote::Fault, why) {
                tracing::warn!(
                    plugin.id = %code.manifest.id,
                    exception.message = %why,
                    "a spare copy trapped"
                );
            }
        } else {
            let mut state = self.lock();
            if state.code.as_ref().is_some_and(|c| Arc::ptr_eq(c, &code)) {
                state.idle.push((thread, copy));
            }
        }
        Some(answer)
    }

    #[cfg(test)]
    pub(crate) fn idle(&self) -> usize {
        self.lock().idle.len()
    }
}

#[cfg(test)]
mod tests;
