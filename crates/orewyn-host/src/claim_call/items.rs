//! `dispense` and `compost` of the behaviour export: a container gives a claimed block an item.

use orewyn_shared::world::behaviour::Held;

use super::{BEHAVIOURS, Taken};
use crate::kernel::{Lent, PluginFault};
use crate::plugin::BlockHook;
use crate::plugin::host::cell::Cell;
use crate::plugin::host::dispense_cost::WitCost;
use crate::plugin::host::host_level::WitWorld;

type Dispense<'a> = (WitWorld, u64, u64, u8, &'a str);
type Cost = (Result<Option<WitCost>, String>,);
type Fed<'a> = (WitWorld, u64, u64, &'a str);

impl Cell {
    /// Calls `dispense`; what the dispenser pays, if the plugin used the item.
    pub(crate) fn block_dispense(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        facing: u8,
        item: &str,
    ) -> Result<Option<Held>, PluginFault> {
        self.claim_call(|copy| {
            let params = |world| -> Dispense<'_> { (world, seed, at, facing, item) };
            let export = BlockHook::Dispense.export();
            copy.with_level::<_, Cost>(level, BEHAVIOURS, export, params)
                .map(|(r,)| r.map(|cost| cost.map(Held::from)))
        })
    }

    /// Calls `compost`; whether the item went in.
    pub(crate) fn block_compost(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        item: &str,
    ) -> Result<bool, PluginFault> {
        self.claim_call(|copy| {
            let params = |world| -> Fed<'_> { (world, seed, at, item) };
            let export = BlockHook::Compost.export();
            copy.with_level::<_, Taken>(level, BEHAVIOURS, export, params)
                .map(|(r,)| r)
        })
    }
}
