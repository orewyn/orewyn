//! The hooks of the blocks that a WebAssembly plugin claims.

use orewyn_shared::world::behaviour::{DispenseAnswer, Held};

use super::WasmPlugin;
use crate::kernel::{ClickAt, PluginFault, Strike, StrikeOutcome};

impl crate::kernel::ClaimedBlocks for WasmPlugin {
    fn answered(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        answered: &crate::kernel::Answered,
    ) -> Result<(), PluginFault> {
        self.locked()?.answered(level, seed, answered)
    }

    fn block_hook(
        &mut self,
        level: &crate::kernel::Lent,
        hook: crate::plugin::BlockHook,
        seed: u64,
        starts: &[u64],
    ) -> Result<(), PluginFault> {
        self.locked()?.block_hook(level, hook, seed, starts)
    }

    fn weather_ticks(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        columns: &[crate::kernel::WeatherColumn],
    ) -> Result<(), PluginFault> {
        self.locked()?.weather_ticks(level, seed, columns)
    }

    fn minecart_ticks(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        carts: &[crate::kernel::ClaimedCart],
    ) -> Result<Vec<crate::kernel::CartState>, PluginFault> {
        self.locked()?.minecart_ticks(level, seed, carts)
    }

    fn block_strike(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        strike: &Strike,
    ) -> Result<StrikeOutcome, PluginFault> {
        self.locked()?.block_strike(level, seed, strike)
    }

    fn grow(
        &mut self,
        level: &crate::kernel::Lent,
        hook: crate::plugin::BlockHook,
        seed: u64,
        at: u64,
    ) -> Result<bool, PluginFault> {
        self.locked()?.grow(level, hook, seed, at)
    }

    fn block_build(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        at: u64,
        head: u32,
        player: Option<crate::plugin::contracts::Handle>,
    ) -> Result<bool, PluginFault> {
        self.locked()?.block_build(level, seed, at, head, player)
    }

    fn block_steps(
        &mut self,
        level: &crate::kernel::Lent,
        hook: crate::plugin::BlockHook,
        seed: u64,
        steps: &[crate::kernel::Footstep],
    ) -> Result<(), PluginFault> {
        self.locked()?.block_steps(level, hook, seed, steps)
    }

    fn block_douses(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        doused: &[crate::kernel::Doused],
    ) -> Result<(), PluginFault> {
        self.locked()?.block_douses(level, seed, doused)
    }

    fn block_use(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        at: u64,
        player: crate::plugin::contracts::Handle,
        click: ClickAt,
        item: &str,
    ) -> Result<Option<Held>, PluginFault> {
        self.locked()?
            .block_use(level, seed, at, player, click, item)
    }

    fn block_compost(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        at: u64,
        item: &str,
    ) -> Result<bool, PluginFault> {
        self.locked()?.block_compost(level, seed, at, item)
    }

    fn block_dispense(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        at: u64,
        facing: u8,
        item: &str,
    ) -> Result<Option<DispenseAnswer>, PluginFault> {
        self.locked()?.block_dispense(level, seed, at, facing, item)
    }

    fn hold_use(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        used: &crate::kernel::HeldCall,
    ) -> Result<u32, PluginFault> {
        self.locked()?.hold_use(level, seed, used)
    }

    fn held_steps(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        uses: &[crate::kernel::HeldCall],
    ) -> Result<Vec<u32>, PluginFault> {
        self.locked()?.held_steps(level, seed, uses)
    }

    fn held_ends(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        uses: &[crate::kernel::HeldCall],
    ) -> Result<(), PluginFault> {
        self.locked()?.held_ends(level, seed, uses)
    }

    fn station(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        at: u64,
        question: &crate::kernel::Question,
    ) -> Result<crate::kernel::Answer, PluginFault> {
        self.locked()?.station(level, seed, at, question)
    }
}
