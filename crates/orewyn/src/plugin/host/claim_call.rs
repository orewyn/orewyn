//! The call of `orewyn:block/behaviour`: the level of one world goes into the store of the
//! copy and comes back after the call, whatever the call did.

use crate::kernel::{Level, PluginFault};

use crate::plugin::contracts::ContractError;
use crate::plugin::host::cell::Cell;
use crate::plugin::host::copy::Copy;
use crate::plugin::host::deadline::arm;
use crate::plugin::host::host_level::WitWorld;

/// The interface that a plugin with claims exports.
pub(crate) const BEHAVIOUR: &str = "orewyn:block/behaviour";

/// Its version.
pub(crate) const BEHAVIOUR_VERSION: &str = "0.1.0";

type Params<'a> = (WitWorld, u64, &'a [u64]);
type Answer = (Result<(), String>,);

impl Copy {
    /// Calls `random-ticks`; the level is in the store while the call runs.
    pub(crate) fn random_ticks(
        &mut self,
        level: &mut Option<Box<Level>>,
        seed: u64,
        ticks: &[u64],
    ) -> Result<(), PluginFault> {
        let Some(world) = level.as_ref().map(|l| WitWorld::from(l.world())) else {
            return Err(PluginFault::Failed("no world".to_owned()));
        };
        std::mem::swap(level, &mut self.store.data_mut().level);
        let result = self.call_ticks(world, seed, ticks);
        std::mem::swap(level, &mut self.store.data_mut().level);
        result
    }

    fn call_ticks(&mut self, world: WitWorld, seed: u64, ticks: &[u64]) -> Result<(), PluginFault> {
        let export = self
            .export(BEHAVIOUR, BEHAVIOUR_VERSION, "random-ticks")
            .map_err(|e: ContractError| PluginFault::Failed(e.to_string()))?;
        let typed = export
            .func
            .typed::<Params<'_>, Answer>(&self.store)
            .map_err(|e| PluginFault::Failed(format!("{e:#}")))?;
        let _running = arm(&mut self.store, &self.shared);
        let (result,) = typed
            .call(&mut self.store, (world, seed, ticks))
            .map_err(|e| PluginFault::Trap(format!("{e:#}")))?;
        result.map_err(PluginFault::Failed)
    }
}

impl Cell {
    pub(crate) fn random_ticks(
        &mut self,
        level: &mut Option<Box<Level>>,
        seed: u64,
        ticks: &[u64],
    ) -> Result<(), PluginFault> {
        let Some(copy) = self.copy.as_mut() else {
            return Err(PluginFault::Trap("no live copy".to_owned()));
        };
        let result = copy.random_ticks(level, seed, ticks);
        if let Err(PluginFault::Trap(why)) = &result {
            let why = why.clone();
            self.renew(&why);
        }
        result
    }
}
