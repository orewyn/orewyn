//! One copy of a plugin: a store, an instance and its entry point.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::PluginLimits;
use crate::kernel::{PluginFault, ScopeContext, TickInput, TickOutput};
use crate::plugin::contracts::{ContractError, Value};
use wasmtime::component::{Component, Func, Instance, Linker, Val};
use wasmtime::{Engine, Store, StoreLimitsBuilder, UpdateDeadline};

use crate::plugin::host::bindings::Extension;
use crate::plugin::host::clock::Clock;
use crate::plugin::host::convert::{context_to_wit, input_to_wit, output_from_wit};
use crate::plugin::host::ctx::{Caller, Ctx, MemoryLimits};
use crate::plugin::host::deadline::{arm, millis};
use crate::plugin::host::typed;
use crate::plugin::host::val::{from_result_val, to_val};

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
    /// The clock of the engine.
    pub clock: Arc<Clock>,
    /// Most bytes that one save may return.
    pub state_max: usize,
}

/// A function that a copy exports, resolved once.
#[derive(Clone, Copy)]
struct Export {
    func: Func,
    /// The call with static types, if the signature has one.
    typed: Option<typed::Invoke>,
}

/// A live copy.
pub struct Copy {
    pub(crate) store: Store<Ctx>,
    pub(crate) instance: Instance,
    entry: Extension,
    /// The exports that were called, by contract and function.
    exports: BTreeMap<String, BTreeMap<String, Export>>,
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

    /// Calls a function that the plugin exports as part of a contract.
    ///
    /// # Errors
    ///
    /// The provider's error, a trap, or a call that does not match the export.
    pub fn contract(
        &mut self,
        contract: &str,
        version: &str,
        function: &str,
        args: &[Value],
    ) -> Result<Value, ContractError> {
        let Export { func, typed } = self.export(contract, version, function)?;
        let _running = arm(&mut self.store, &self.shared);
        if let Some(result) = typed.and_then(|call| call(func, &mut self.store, args)) {
            return result;
        }
        crate::plugin::host::val::fits(&func.ty(&self.store), args)?;
        let params: Vec<Val> = args.iter().map(to_val).collect();
        let mut results = [Val::Bool(false)];
        func.call(&mut self.store, &params, &mut results)
            .map_err(|e| ContractError::Trapped(format!("{e:#}")))?;
        let [result] = &results;
        from_result_val(result)
    }

    fn export(
        &mut self,
        contract: &str,
        version: &str,
        function: &str,
    ) -> Result<Export, ContractError> {
        if let Some(export) = self.exports.get(contract).and_then(|c| c.get(function)) {
            return Ok(*export);
        }
        let bad = || ContractError::BadCall(format!("the plugin exports no {contract}.{function}"));
        let inst = self
            .instance
            .get_export_index(&mut self.store, None, &format!("{contract}@{version}"))
            .ok_or_else(bad)?;
        let idx = self
            .instance
            .get_export_index(&mut self.store, Some(&inst), function)
            .ok_or_else(bad)?;
        let func = self
            .instance
            .get_func(&mut self.store, idx)
            .ok_or_else(bad)?;
        let typed = typed::invoker(&func.ty(&self.store));
        let export = Export { func, typed };
        self.exports
            .entry(contract.to_owned())
            .or_default()
            .insert(function.to_owned(), export);
        Ok(export)
    }
}
