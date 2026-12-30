//! The mobs of a plugin: the typed side of `orewyn:mobs/api`
//! ([ADR-0593](../../docs/adr/ADR-0593-a-plugin-runs-the-mobs-of-a-world.md)).
//!
//! The instance makes one for each plugin that a world names in `mobs`. The plugins load after
//! that, so it is bound to the contract registry later, and asks then what the mobs are.

use crate::plugin::logs::{self, Quote};
use orewyn_model::clock::sleep_blocking;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use orewyn_shared::world::db::{Wire, decode, encode};
use orewyn_shared::world::mobs::{MobAnswer, MobBatch, MobSense, MobType, RemoteMobs, SpawnList};

use crate::kernel::{PluginAnswer, PluginCall, SharedHandles, deliver_mobs};
use crate::plugin::contracts::generated::orewyn_mobs_api as mobs_api;
use crate::plugin::contracts::{ContractError, Handle, Registry};
use crate::plugin::host::BootError;

mod broken;
mod isolate;
mod lists;
mod types;

use broken::{Broken, Turn};
use mobs_api::MobsApi;

const TRIES: u32 = 20_000;
const PAUSE: Duration = Duration::from_micros(250);

struct Bound {
    api: Arc<dyn MobsApi>,
    handles: SharedHandles,
    types: BTreeMap<String, MobType>,
    spawns: Vec<SpawnList>,
}

/// The mobs that a plugin of the instance runs.
pub struct WasmMobs {
    plugin: String,
    bound: OnceLock<Bound>,
    broken: Mutex<Broken>,
    /// How many times each world asked: its ticks with mobs.
    ticks: Mutex<BTreeMap<String, u64>>,
}

impl std::fmt::Debug for WasmMobs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("WasmMobs").field(&self.plugin).finish()
    }
}

/// Sends one call to the mobs of the plugin, and gives the bytes that it answers.
fn answered(api: &dyn MobsApi, call: PluginCall) -> Result<Vec<u8>, ContractError> {
    match deliver_mobs(api, call) {
        PluginAnswer::Mobs(answer) => answer,
        _ => Err(ContractError::BadCall("not a call of mobs".to_owned())),
    }
}

/// One answer that the plugin gives at load, decoded.
fn asked<T: Wire>(api: &dyn MobsApi, call: impl Fn() -> PluginCall) -> Result<T, String> {
    patiently(|| answered(api, call()))
        .map_err(|e| e.to_string())
        .and_then(|bytes| decode(&bytes).ok_or_else(|| "they are not valid".to_owned()))
}

/// Calls the plugin, and waits for a copy that is busy with a tick.
fn patiently<T>(call: impl Fn() -> Result<T, ContractError>) -> Result<T, ContractError> {
    for _ in 0..TRIES {
        match call() {
            Err(ContractError::Busy(_)) => sleep_blocking(PAUSE),
            other => return other,
        }
    }
    call()
}

impl WasmMobs {
    /// The mobs that `plugin` provides, once the plugins have loaded.
    #[must_use]
    pub fn new(plugin: &str) -> Arc<Self> {
        Arc::new(Self {
            plugin: plugin.to_owned(),
            bound: OnceLock::new(),
            broken: Mutex::default(),
            ticks: Mutex::default(),
        })
    }

    /// Binds to the provider in the registry, and asks it what its mobs are.
    ///
    /// # Errors
    ///
    /// When the plugin is not the provider of `orewyn:mobs/api`, or cannot say what its mobs
    /// are.
    pub(crate) fn bind(
        &self,
        registry: &Registry,
        handles: &SharedHandles,
        world: &str,
    ) -> Result<(), BootError> {
        let provider = registry.provider_of(mobs_api::INFO.id);
        let api = mobs_api::get(registry).filter(|_| provider.as_deref() == Some(&self.plugin));
        let Some(api) = api else {
            return Err(BootError::Kernel(format!(
                "a world names the mobs `{}`, but no plugin with that ID provides `{}`{}",
                self.plugin,
                mobs_api::INFO.id,
                provider.map_or_else(String::new, |p| format!(" (`{p}` does)")),
            )));
        };
        let handle = handles.ensure_world(world);
        let cannot = |what: &str, e: String| {
            BootError::Kernel(format!("`{}` cannot say {what}: {e}", self.plugin))
        };
        let types: Vec<MobType> = asked(api.as_ref(), || PluginCall::Types { world: handle })
            .map_err(|e| cannot("what its mobs are", e))?;
        if let Some(wrong) = types.iter().find(|t| !t.is_valid()) {
            let why = format!("the rules or items of `{}` are out of bounds", wrong.kind);
            return Err(cannot("what its mobs are", why));
        }
        let mounts = |t: &&MobType| t.mount.as_ref().is_some_and(|m| !m.is_valid());
        if let Some(wrong) = types.iter().find(mounts) {
            let why = format!("the mount of `{}` is out of bounds", wrong.kind);
            return Err(cannot("what its mobs are", why));
        }
        let types = types.into_iter().map(|t| (t.kind.clone(), t)).collect();
        let spawns = asked(api.as_ref(), || PluginCall::Spawns { world: handle })
            .and_then(lists::checked)
            .map_err(|e| cannot("where its mobs spawn", e))?;
        let _ = self.bound.set(Bound {
            api,
            handles: handles.clone(),
            types,
            spawns,
        });
        Ok(())
    }

    fn kind(&self, kind: &str) -> Option<&MobType> {
        self.bound.get()?.types.get(kind)
    }

    /// The answers for `mobs`, asked with what `batch` shares; `None` when the call trapped.
    fn ask(
        &self,
        bound: &Bound,
        world: Handle,
        batch: &mut MobBatch,
        mobs: &[MobSense],
    ) -> Option<Vec<MobAnswer>> {
        batch.mobs = mobs.to_vec();
        let bytes = encode(batch);
        let answer = patiently(|| {
            let batch = bytes.clone();
            answered(bound.api.as_ref(), PluginCall::Think { world, batch })
        });
        let failed = match answer.map(|b| decode::<Vec<MobAnswer>>(&b)) {
            Ok(Some(answers)) => return Some(answers),
            Ok(None) => "the answers are not valid".to_owned(),
            Err(ContractError::Trapped(_)) => return None,
            Err(e) => e.to_string(),
        };
        if let Some(why) = logs::quote(&self.plugin, Quote::Fault, failed) {
            tracing::warn!(
                plugin.id = %self.plugin,
                exception.message = %why,
                "the mobs got no answer"
            );
        }
        Some(Vec::new())
    }
}

impl RemoteMobs for WasmMobs {
    fn think(&self, world: &str, batch: &MobBatch) -> Vec<MobAnswer> {
        let Some(bound) = self.bound.get() else {
            return Vec::new();
        };
        let handle = bound.handles.ensure_world(world);
        let mut broken = self.broken.lock().unwrap_or_else(PoisonError::into_inner);
        let now = {
            let mut ticks = self.ticks.lock().unwrap_or_else(PoisonError::into_inner);
            let ticks = ticks.entry(world.to_owned()).or_default();
            *ticks += 1;
            *ticks
        };
        let turn = |turn| {
            let mobs = batch.mobs.iter();
            mobs.filter(|m| broken.turn(m.number, now) == turn)
                .cloned()
                .collect::<Vec<_>>()
        };
        let (together, alone) = (turn(Turn::Together), turn(Turn::Alone));
        let mut shared = MobBatch {
            mobs: Vec::new(),
            ..batch.clone()
        };
        let mut call = |mobs: &[MobSense]| self.ask(bound, handle, &mut shared, mobs);
        let (mut answers, culprits) = isolate::isolate(&together, &mut call);
        let mut trapped: Vec<&MobSense> =
            culprits.iter().filter_map(|&n| together.get(n)).collect();
        for mob in &alone {
            match call(std::slice::from_ref(mob)) {
                Some(more) => {
                    broken.healed(mob.number);
                    answers.extend(more);
                }
                None => trapped.push(mob),
            }
        }
        for mob in trapped {
            if broken.trapped(mob.number, now) {
                tracing::error!(
                    target: "orewyn::alert",
                    {
                        plugin.id = %self.plugin,
                        minecraft.world.id = %world,
                        minecraft.entity.type = %mob.kind,
                        minecraft.entity.id = mob.number
                    },
                    "the mind of a mob traps"
                );
            }
        }
        answers
    }
}
