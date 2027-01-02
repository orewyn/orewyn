//! `douses` of the behaviour export.

use super::{BEHAVIOURS, Done};
use crate::kernel::{Doused, Lent, PluginFault};
use crate::plugin::BlockHook;
use crate::plugin::host::cell::Cell;
use crate::plugin::host::convert::client::footstep::WitDoused;
use crate::plugin::host::host_level::WitWorld;

type Douses<'a> = (WitWorld, u64, &'a [WitDoused]);

impl Cell {
    /// Calls `douses`.
    pub(crate) fn block_douses(
        &mut self,
        level: &Lent,
        seed: u64,
        doused: &[Doused],
    ) -> Result<(), PluginFault> {
        let doused: Vec<WitDoused> = doused.iter().map(WitDoused::from).collect();
        self.claim_call(|copy| {
            let params = |world| -> Douses<'_> { (world, seed, &doused) };
            let name = BlockHook::Douse.export();
            copy.with_level::<_, Done>(level, BEHAVIOURS, name, params)
                .map(|(r,)| r)
        })
    }
}
