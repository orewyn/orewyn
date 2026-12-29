//! `build` of the behaviour export.

use super::{BEHAVIOURS, Taken};
use crate::kernel::{Lent, PluginFault};
use crate::plugin::BlockHook;
use crate::plugin::contracts::Handle;
use crate::plugin::host::cell::Cell;
use crate::plugin::host::host_level::WitWorld;

type Head = (WitWorld, u64, u64, u32, Option<WitWorld>);

impl Cell {
    /// Calls `build`; whether the plugin took the head.
    pub(crate) fn block_build(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        head: u32,
        player: Option<Handle>,
    ) -> Result<bool, PluginFault> {
        self.claim_call(|copy| {
            let params = |world| -> Head { (world, seed, at, head, player.map(Into::into)) };
            let name = BlockHook::Build.export();
            copy.with_level::<_, Taken>(level, BEHAVIOURS, name, params)
                .map(|(r,)| r)
        })
    }
}
