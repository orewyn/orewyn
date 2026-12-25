//! Spare copies of an instance-scope world generator, so that the pool workers that call it do
//! not wait for each other
//! ([ADR 0400](../../docs/adr/0400-a-generator-copy-for-each-worker.md)).
//!
//! `generate` is a pure function of its arguments, so which copy answers cannot change a chunk.
//! A call takes the plugin's own copy when it is free and a spare one when it is not. There are
//! never more spares than calls that ran at the same time, which the pool bounds by its workers.
//! A plugin with state hooks keeps its one copy: a spare would not have its state.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::kernel::ScopeContext;
use crate::plugin::contracts::generated::orewyn_world_gen_api as world_gen_api;
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::{Manifest, PluginId};

use crate::plugin::host::copy::{Copy, Shared};

/// The room that the engine keeps for spare copies: one for each pool worker of each generator
/// plugin. `workers` 0 is the number of cores, as for the pool.
pub(crate) fn room(manifests: &[Manifest], enabled: &[PluginId], workers: u32) -> usize {
    let workers = match workers {
        0 => std::thread::available_parallelism().map_or(1, usize::from),
        n => n as usize,
    };
    let generators = manifests
        .iter()
        .filter(|m| enabled.contains(&m.id) && m.provides.contains_key(world_gen_api::INFO.id))
        .count();
    generators * workers
}

#[derive(Default)]
struct State {
    /// The code to copy. `None`: the plugin takes no spares.
    code: Option<Arc<Shared>>,
    idle: Vec<Copy>,
}

/// The spare copies of one plugin.
pub(crate) struct Spares {
    context: ScopeContext,
    /// The trap count of the plugin, shared with its own copy.
    traps: Arc<AtomicU32>,
    state: Mutex<State>,
}

impl Spares {
    pub(crate) fn new(context: ScopeContext, traps: Arc<AtomicU32>) -> Self {
        Self {
            context,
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
        let code = (!own.has_state()).then(|| Arc::clone(&own.shared));
        let old = std::mem::replace(
            &mut *self.lock(),
            State {
                code,
                idle: Vec::new(),
            },
        );
        drop(old);
    }

    /// The plugin is off: no spare answers from here on.
    pub(crate) fn close(&self) {
        let old = std::mem::take(&mut *self.lock());
        drop(old);
    }

    /// Answers a call that found the plugin's own copy busy. `None`: the call is not one that a
    /// spare may answer.
    pub(crate) fn call(
        &self,
        contract: &str,
        version: &str,
        function: &str,
        args: &[Value],
    ) -> Option<Result<Value, ContractError>> {
        if contract != world_gen_api::INFO.id || function != "generate" {
            return None;
        }
        let (code, idle) = {
            let mut state = self.lock();
            (Arc::clone(state.code.as_ref()?), state.idle.pop())
        };
        let copy = match idle {
            Some(copy) => Ok(copy),
            None => Copy::new(&code, &self.context),
        };
        let mut copy = match copy {
            Ok(copy) => copy,
            Err(why) => {
                tracing::error!(
                    plugin.id = %code.manifest.id,
                    exception.message = %why,
                    "a spare copy did not start, so there are no more"
                );
                self.close();
                return None;
            }
        };
        let answer = copy.contract(contract, version, function, args);
        if let Err(ContractError::Trapped(why)) = &answer {
            self.traps.fetch_add(1, Ordering::Relaxed);
            tracing::warn!(
                plugin.id = %code.manifest.id,
                exception.message = %why,
                "a spare copy trapped"
            );
        } else {
            let mut state = self.lock();
            if state.code.as_ref().is_some_and(|c| Arc::ptr_eq(c, &code)) {
                state.idle.push(copy);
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
