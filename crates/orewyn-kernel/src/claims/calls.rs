//! What a plugin that claims blocks is called for.

use super::{Answer, Lent, Question};
use crate::kernel::claims::Footstep;
use crate::kernel::plugin::PluginFault;
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::behaviour::Held;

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

    /// A player right-clicks a claimed block; whether the plugin took the use.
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
        hand: (u8, bool),
        item: &str,
    ) -> Result<bool, PluginFault>;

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
    ) -> Result<Option<Held>, PluginFault>;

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
