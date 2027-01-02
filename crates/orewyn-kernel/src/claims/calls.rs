//! What a plugin that claims blocks is called for.

use super::{
    Answer, Answered, CartState, ClaimedCart, ClickAt, HeldCall, Lent, Question, Strike,
    StrikeOutcome, WeatherColumn,
};
use crate::kernel::claims::{Doused, Footstep};
use crate::kernel::plugin::PluginFault;
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::behaviour::{DispenseAnswer, Held};

/// The calls of a plugin that claims blocks. The blocks of one world are lent to it in
/// `level` for the call, and the tick takes them back at the hard deadline of a call in step
/// ([ADR-0649](../../../../docs/adr/ADR-0649-a-call-in-step-never-keeps-the-tick.md)).
pub trait ClaimedBlocks {
    /// Gives the plugin what happened to its claimed blocks of one world.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_hook(
        &mut self,
        level: &Lent,
        hook: BlockHook,
        seed: u64,
        starts: &[u64],
    ) -> Result<(), PluginFault>;

    /// Calls `dispense-answered` or `build-answered` with the answer to a question of the
    /// plugin.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn answered(
        &mut self,
        _level: &Lent,
        _seed: u64,
        _answered: &Answered,
    ) -> Result<(), PluginFault> {
        Ok(())
    }

    /// Calls `step-ons` or `fall-ons` with those on the claimed blocks of one world.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_steps(
        &mut self,
        level: &Lent,
        hook: BlockHook,
        seed: u64,
        steps: &[Footstep],
    ) -> Result<(), PluginFault>;

    /// Calls `weather-ticks` with columns of one world.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn weather_ticks(
        &mut self,
        level: &Lent,
        seed: u64,
        columns: &[WeatherColumn],
    ) -> Result<(), PluginFault>;

    /// Calls `minecart-ticks` with the minecarts of one world; the move of each.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn minecart_ticks(
        &mut self,
        level: &Lent,
        seed: u64,
        carts: &[ClaimedCart],
    ) -> Result<Vec<CartState>, PluginFault>;

    /// Calls `douses` with the burning bodies that the claimed blocks of one world put out.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_douses(
        &mut self,
        level: &Lent,
        seed: u64,
        doused: &[Doused],
    ) -> Result<(), PluginFault>;

    /// A player right-clicks a claimed block; what the use costs, if the plugin took it.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_use(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        player: Handle,
        click: ClickAt,
        item: &str,
    ) -> Result<Option<Held>, PluginFault>;

    /// A dispenser uses `item` on a claimed block; what it pays, if the plugin used it.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_dispense(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        facing: u8,
        item: &str,
    ) -> Result<Option<DispenseAnswer>, PluginFault>;

    /// One `item` goes into a claimed composter; whether the plugin took it.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_compost(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        item: &str,
    ) -> Result<bool, PluginFault>;

    /// A block with the claim `build` is set; whether the plugin took it.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_build(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        head: u32,
        player: Option<Handle>,
    ) -> Result<bool, PluginFault>;

    /// A projectile hit a claimed block; what the core then does for it.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_strike(
        &mut self,
        level: &Lent,
        seed: u64,
        strike: &Strike,
    ) -> Result<StrikeOutcome, PluginFault>;

    /// Calls `bone-meal`, `grow-tree` or `lightning-strike` of a claimed block; whether the block took it.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn grow(
        &mut self,
        level: &Lent,
        hook: BlockHook,
        seed: u64,
        at: u64,
    ) -> Result<bool, PluginFault>;

    /// A player right-clicks a block of a `held-use` claim; the ticks that the plugin holds
    /// the item for, 0 to leave the use.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn hold_use(&mut self, level: &Lent, seed: u64, used: &HeldCall) -> Result<u32, PluginFault>;

    /// Calls `held-steps`: the durability that the item of each hold loses.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn held_steps(
        &mut self,
        level: &Lent,
        seed: u64,
        uses: &[HeldCall],
    ) -> Result<Vec<u32>, PluginFault>;

    /// Calls `held-ends` with the holds that ended.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn held_ends(&mut self, level: &Lent, seed: u64, uses: &[HeldCall]) -> Result<(), PluginFault>;

    /// Asks the plugin that claims a station block what it does.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn station(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        question: &Question,
    ) -> Result<Answer, PluginFault>;
}
