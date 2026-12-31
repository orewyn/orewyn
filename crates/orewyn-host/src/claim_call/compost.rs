//! `compost` of the behaviour export.

use super::{BEHAVIOURS, Taken};
use crate::kernel::{Lent, PluginFault};
use crate::plugin::BlockHook;
use crate::plugin::host::cell::Cell;
use crate::plugin::host::host_level::WitWorld;

type Fed<'a> = (WitWorld, u64, u64, &'a str);

impl Cell {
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
