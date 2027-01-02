//! `use-block`, `hit-block` and `dispense`: what players and dispensers do to a block.

use orewyn_shared::world::behaviour::{DispenseAnswer, Held};

use super::{Answer, BEHAVIOURS, Cost, Dispense, Done, Hit, Use};
use crate::kernel::{ClickAt, Lent, PluginFault};
use crate::plugin::BlockHook;
use crate::plugin::contracts::Handle;
use crate::plugin::host::cell::Cell;

impl Cell {
    /// Calls `use-block`; what the use costs, if the plugin took it.
    pub(crate) fn block_use(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        player: Handle,
        click: ClickAt,
        item: &str,
    ) -> Result<Option<Held>, PluginFault> {
        self.claim_call(|copy| {
            let ClickAt {
                face,
                cursor: [x, y, z],
                off_hand,
            } = click;
            let player = player.into();
            let params =
                |world| -> Use<'_> { (world, seed, at, player, face, (x, y, z), off_hand, item) };
            copy.with_level::<_, Cost>(level, BEHAVIOURS, BlockHook::Use.export(), params)
                .map(|(r,)| r.map(|cost| cost.map(Held::from)))
        })
    }

    /// Calls `hit-block`.
    pub(crate) fn block_hit(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        player: Handle,
    ) -> Result<(), PluginFault> {
        self.claim_call(|copy| {
            let player = player.into();
            let params = |world| -> Hit { (world, seed, at, player) };
            copy.with_level::<_, Done>(level, BEHAVIOURS, BlockHook::Hit.export(), params)
                .map(|(r,)| r)
        })
    }

    /// Calls `dispense`; what the block does with the item, unless the plugin lets it be.
    pub(crate) fn block_dispense(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        facing: u8,
        item: &str,
    ) -> Result<Option<DispenseAnswer>, PluginFault> {
        self.claim_call(|copy| {
            let params = |world| -> Dispense<'_> { (world, seed, at, facing, item) };
            let export = BlockHook::Dispense.export();
            copy.with_level::<_, Answer>(level, BEHAVIOURS, export, params)
                .map(|(r,)| r.map(|answer| answer.map(DispenseAnswer::from)))
        })
    }
}
