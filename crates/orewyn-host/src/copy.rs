//! One copy of a plugin: a store, an instance and its entry point.

use orewyn_model::clock::{Clock as _, SystemClock};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::kernel::{PluginFault, TickInput, TickOutput, Worlds};
use wasmtime::component::Instance;
use wasmtime::{Store, UpdateDeadline};

use crate::plugin::host::bindings::Plugin;
use crate::plugin::host::convert::{input_to_wit, output_from_wit};
use crate::plugin::host::copy_calls::Export;
use crate::plugin::host::ctx::{Caller, Ctx};
use crate::plugin::host::deadline::{arm, millis};
use crate::plugin::host::limits::{MemoryLimits, bind};
pub use crate::plugin::host::shared::Shared;
use crate::plugin::host::shared_cache;
use crate::plugin::host::telemetry::OpenSpans;

/// A live copy.
pub struct Copy {
    pub(crate) store: Store<Ctx>,
    pub(crate) instance: Instance,
    entry: Plugin,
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
    pub fn new(shared: &Arc<Shared>) -> Result<Self, String> {
        Self::born(shared, None)
    }

    /// As [`Copy::new`], for a plugin that is not on yet: `init` and `start` read `born`.
    pub(crate) fn born(shared: &Arc<Shared>, born: Option<&Arc<Worlds>>) -> Result<Self, String> {
        let mut copy = Self::initialised(shared, born)?;
        copy.start(born)?;
        Ok(copy)
    }

    /// A copy that ran `init` only: what a job runs, so that no start hook calls the host.
    pub(crate) fn unstarted(shared: &Arc<Shared>) -> Result<Self, String> {
        Self::initialised(shared, None)
    }

    fn initialised(shared: &Arc<Shared>, born: Option<&Arc<Worlds>>) -> Result<Self, String> {
        let limits = shared.limits;
        let mut store = Store::new(
            &shared.engine,
            Ctx {
                limits: MemoryLimits::new(limits.memory_mib),
                overrun: false,
                deciding: false,
                sends: false,
                job_raised: Vec::new(),
                holder: shared_cache::next_holder(),
                started: SystemClock.now(),
                spans: OpenSpans::default(),
                level: None,
                reading: crate::kernel::Reading::default(),
                shared: Arc::clone(shared),
                caller: Caller {
                    plugin: shared.manifest.id.to_string(),
                    call: 0,
                    changes_blocks: shared
                        .manifest
                        .permissions
                        .request
                        .contains("host:blocks/write"),
                    components: shared
                        .manifest
                        .components
                        .iter()
                        .map(|(name, def)| (name.clone(), def.size as usize))
                        .collect(),
                },
            },
        );
        bind(&mut store, |c| &mut c.limits);
        let extra = millis(limits.hang_deadline).saturating_sub(millis(limits.soft_deadline));
        let id = shared.manifest.id.to_string();
        store.epoch_deadline_callback(move |mut cx| {
            if cx.data().overrun {
                return Err(wasmtime::Error::msg("the hang deadline passed"));
            }
            cx.data_mut().overrun = true;
            let id = id.clone();
            crate::plugin::logs::in_turn(move || {
                tracing::warn!(plugin.id = %id, "a call passed the soft deadline");
            });
            Ok(UpdateDeadline::Continue(extra.max(1)))
        });
        let mut copy = Self::arm_new(shared, store)?;
        copy.init(born)?;
        Ok(copy)
    }

    fn arm_new(shared: &Arc<Shared>, mut store: Store<Ctx>) -> Result<Self, String> {
        let _running = arm(&mut store, shared);
        let instance = shared
            .linker
            .instantiate(&mut store, &shared.component)
            .map_err(|e| format!("instantiating: {e}"))?;
        let entry = Plugin::new(&mut store, &instance).map_err(|e| no_entry(shared, &e))?;
        Ok(Self {
            store,
            instance,
            entry,
            exports: BTreeMap::new(),
            shared: Arc::clone(shared),
        })
    }

    fn init(&mut self, born: Option<&Arc<Worlds>>) -> Result<(), String> {
        let _running = arm(&mut self.store, &self.shared);
        self.give_view(born);
        let id = self.shared.manifest.id.to_string();
        let req = self
            .entry
            .orewyn_plugin_entry()
            .call_init(&mut self.store, &id)
            .map_err(|e| format!("init trapped: {e}"))?
            .map_err(|e| format!("init failed: {e}"))?;
        self.shared.ticks.store(req.ticks, Ordering::Relaxed);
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

    /// Makes the call that runs read `born`, when there is one.
    fn give_view(&self, born: Option<&Arc<Worlds>>) {
        if let Some(view) = born {
            self.store.data().reading.give(Arc::clone(view));
        }
    }

    fn start(&mut self, born: Option<&Arc<Worlds>>) -> Result<(), String> {
        let _running = arm(&mut self.store, &self.shared);
        self.give_view(born);
        self.entry
            .orewyn_plugin_entry()
            .call_start(&mut self.store)
            .map_err(|e| format!("start trapped: {e}"))?
            .map_err(|e| format!("start failed: {e}"))
    }

    /// Runs one tick.
    ///
    /// # Errors
    ///
    /// A trap (the caller renews the copy) or the plugin's own error.
    pub fn tick(&mut self, input: TickInput) -> Result<TickOutput, PluginFault> {
        let _running = arm(&mut self.store, &self.shared);
        self.store.data_mut().deciding = !input.decide.is_empty();
        self.store.data_mut().sends = input.decide.is_empty();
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
        self.store.data_mut().sends = false;
        Ok(out)
    }
}

/// Why the entry point of a component is not the host's. A package of another build of Orewyn
/// says what to build it with: Wasmtime only names what is missing. Its contract version says
/// nothing, as a contract keeps its version while it changes.
fn no_entry(shared: &Shared, why: &wasmtime::Error) -> String {
    let ty = shared.component.component_type();
    let entry = ty
        .exports(&shared.engine)
        .any(|(name, _)| name.starts_with("orewyn:plugin/entry@"));
    if !entry {
        return format!("exports: {why}");
    }
    format!(
        "it was built with another build of Orewyn than this one; build it with Orewyn {} (commit {}): set that commit as the `rev` of `orewyn-sdk` in its Cargo.toml and use the `cargo orewyn` of that build",
        env!("CARGO_PKG_VERSION"),
        shared.commit,
    )
}
