//! `projectile-hit` of the behaviour export.

use super::BEHAVIOURS;
use crate::kernel::{Lent, PluginFault, Strike, StrikeOutcome};
use crate::plugin::BlockHook;
use crate::plugin::host::cell::Cell;
use crate::plugin::host::convert::client::strike::{WitOutcome, WitStrike};
use crate::plugin::host::host_level::WitWorld;

type Hit<'a> = (WitWorld, u64, &'a WitStrike);
type Outcome = (Result<WitOutcome, String>,);

impl Cell {
    /// Calls `projectile-hit`; what the core then does for the block.
    pub(crate) fn block_strike(
        &mut self,
        level: &Lent,
        seed: u64,
        strike: &Strike,
    ) -> Result<StrikeOutcome, PluginFault> {
        let strike = WitStrike::from(strike);
        self.claim_call(|copy| {
            let params = |world| -> Hit<'_> { (world, seed, &strike) };
            let name = BlockHook::ProjectileHit.export();
            copy.with_level::<_, Outcome>(level, BEHAVIOURS, name, params)
                .map(|(r,)| r.map(StrikeOutcome::from))
        })
    }
}
