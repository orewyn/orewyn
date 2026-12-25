//! One copy of a plugin: a store, an instance and its entry point.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::PluginLimits;
use crate::kernel::{PluginFault, ScopeContext, TickInput, TickOutput};
use wasmtime::component::{Component, Instance, Linker};
use wasmtime::{Engine, Store, StoreLimitsBuilder, UpdateDeadline};

use crate::plugin::host::bindings::Extension;
use crate::plugin::host::clock::Clock;
use crate::plugin::host::convert::{context_to_wit, input_to_wit, output_from_wit};
use crate::plugin::host::copy_calls::Export;
use crate::plugin::host::ctx::{Caller, Ctx, MemoryLimits};
use crate::plugin::host::deadline::{arm, millis};
use crate::plugin::host::telemetry::{OpenSpans, PluginTelemetry};

/// What every copy of one plugin ID shares.
pub struct Shared {
    /// The engine.
    pub engine: Engine,
    /// The compiled package.
    pub component: Component,
    /// The imports, already checked.
    pub linker: Linker<Ctx>,
    /// The plugin's manifest.
    pub manifest: crate::plugin::Manifest,
    /// Time and memory limits.
    pub limits: PluginLimits,
    /// Most calls to another scope in one call.
    pub max_rounds: u32,
    /// What the copies record.
    pub telemetry: Arc<PluginTelemetry>,
    /// The clock of the engine.
    pub clock: Arc<Clock>,
    /// Most bytes that one save may return.
    pub state_max: usize,
}

/// A live copy.
pub struct Copy {
    pub(crate) store: Store<Ctx>,
    pub(crate) instance: Instance,
    entry: Extension,
    /// The exports that were called, by contract and function.
    pub(super) exports: BTreeMap<String, BTreeMap<String, Export>>,
    pub(crate) shared: Arc<Shared>,
}

impl Copy {
    /// Starts a copy and runs its `init`.
    ///
    /// # Errors
    ///
    /// A reason for the log: instantiation failed, `init` failed or trapped,
    /// or the plugin uses more than its manifest declares.
    pub fn new(shared: &Arc<Shared>, context: &ScopeContext) -> Result<Self, String> {
        let mut copy = Self::unstarted(shared, context)?;
        copy.start(context)?;
        Ok(copy)
    }

    /// A copy that ran `init` only: what a job runs, so that no start hook calls the host.
    pub(crate) fn unstarted(shared: &Arc<Shared>, context: &ScopeContext) -> Result<Self, String> {
        let limits = shared.limits;
        let mut store = Store::new(
            &shared.engine,
            Ctx {
                limits: MemoryLimits::new(
                    StoreLimitsBuilder::new()
                        .memory_size((limits.memory_mib as usize) << 20)
                        .trap_on_grow_failure(true)
                        .build(),
                ),
                overrun: false,
                deciding: false,
                queued: 0,
                max_rounds: shared.max_rounds,
                ticks: shared.clock.ticks(),
                deadline_at: 0,
                spans: OpenSpans::default(),
                shared: Arc::clone(shared),
                caller: Caller {
                    plugin: shared.manifest.id.to_string(),
                    world: (!context.world.is_empty()).then(|| context.world.clone()),
                    region: context.region.map_or(0, |r| r.0),
                    components: shared
                        .manifest
                        .components
                        .iter()
                        .map(|(name, def)| (name.clone(), def.size as usize))
                        .collect(),
                },
            },
        );
        store.limiter(|c| &mut c.limits);
        let extra = millis(limits.hard_deadline).saturating_sub(millis(limits.soft_deadline));
        let id = shared.manifest.id.to_string();
        store.epoch_deadline_callback(move |mut cx| {
            if cx.data().overrun {
                return Err(wasmtime::Error::msg("the hard deadline passed"));
            }
            cx.data_mut().overrun = true;
            cx.data_mut().deadline_at += extra.max(1);
            tracing::warn!(plugin.id = %id, "a call passed the soft deadline");
            Ok(UpdateDeadline::Continue(extra.max(1)))
        });
        let mut copy = Self::arm_new(shared, store)?;
        copy.init()?;
        Ok(copy)
    }

    fn arm_new(shared: &Arc<Shared>, mut store: Store<Ctx>) -> Result<Self, String> {
        let _running = arm(&mut store, shared);
        let instance = shared
            .linker
            .instantiate(&mut store, &shared.component)
            .map_err(|e| format!("instantiating: {e}"))?;
        let entry = Extension::new(&mut store, &instance).map_err(|e| format!("exports: {e}"))?;
        Ok(Self {
            store,
            instance,
            entry,
            exports: BTreeMap::new(),
            shared: Arc::clone(shared),
        })
    }

    fn init(&mut self) -> Result<(), String> {
        let _running = arm(&mut self.store, &self.shared);
        let id = self.shared.manifest.id.to_string();
        let req = self
            .entry
            .orewyn_plugin_entry()
            .call_init(&mut self.store, &id)
            .map_err(|e| format!("init trapped: {e}"))?
            .map_err(|e| format!("init failed: {e}"))?;
        let m = &self.shared.manifest;
        for read in &req.reads {
            let declared = m.queries.values().any(|q| q.read.contains(read));
            if !declared {
                return Err(format!(
                    "its code reads `{read}` but no query of the manifest declares it"
                ));
            }
        }
        for c in &req.contracts {
            if !m.requires.contains_key(c) && !m.optional.contains_key(c) {
                return Err(format!(
                    "its code uses `{c}` but the manifest does not declare it"
                ));
            }
        }
        Ok(())
    }

    fn start(&mut self, context: &ScopeContext) -> Result<(), String> {
        let _running = arm(&mut self.store, &self.shared);
        self.entry
            .orewyn_plugin_entry()
            .call_start(&mut self.store, &context_to_wit(context))
            .map_err(|e| format!("start trapped: {e}"))?
            .map_err(|e| format!("start failed: {e}"))
    }

    /// Runs one tick.
    ///
    /// # Errors
    ///
    /// A trap (the caller renews the copy) or the plugin's own error.
    pub fn tick(&mut self, input: &TickInput) -> Result<TickOutput, PluginFault> {
        let _running = arm(&mut self.store, &self.shared);
        self.store.data_mut().deciding = !input.decide.is_empty();
        let wit = input_to_wit(input);
        let out = self
            .entry
            .orewyn_plugin_entry()
            .call_tick(&mut self.store, &wit)
            .map_err(|e| PluginFault::Trap(format!("{e:#}")))?
            .map_err(PluginFault::Failed)?;
        let mut out = output_from_wit(out);
        out.overran = self.store.data().overrun;
        self.store.data_mut().deciding = false;
        Ok(out)
    }
}
