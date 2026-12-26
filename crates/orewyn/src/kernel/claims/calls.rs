//! What a plugin that claims blocks is called for.

use super::{Answer, Level, Question};
use crate::kernel::plugin::PluginFault;
use crate::kernel::slot::PluginSlot;
use crate::plugin::BlockHook;
use crate::plugin::contracts::Handle;

/// The calls of a plugin that claims blocks. The blocks of one world are lent to it in
/// `level` for the call.
pub trait ClaimedBlocks {
    /// Gives the plugin what happened to its claimed blocks of one world.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_hook(
        &mut self,
        level: &mut Option<Box<Level>>,
        hook: BlockHook,
        seed: u64,
        starts: &[u64],
    ) -> Result<(), PluginFault>;

    /// A player right-clicks a claimed block; whether the plugin took the use.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_use(
        &mut self,
        level: &mut Option<Box<Level>>,
        seed: u64,
        at: u64,
        player: Handle,
        hand: (u8, bool),
        item: &str,
    ) -> Result<bool, PluginFault>;

    /// Asks the plugin that claims a station block what it does.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn station(
        &mut self,
        level: &mut Option<Box<Level>>,
        seed: u64,
        at: u64,
        question: &Question,
    ) -> Result<Answer, PluginFault>;
}

/// The claim calls of the plugin in `slot`.
pub(super) fn of(slot: &mut PluginSlot) -> Result<&mut dyn ClaimedBlocks, PluginFault> {
    slot.instance
        .claimed()
        .ok_or_else(|| PluginFault::Failed("no behaviour".to_owned()))
}
