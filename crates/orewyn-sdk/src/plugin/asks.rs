//! What a plugin does with the answer to a question about the claims of other plugins.
//! `#[orewyn::handlers]` writes this trait next to [`Handlers`](super::Handlers).

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;

/// The answers that a plugin asks for from its block hooks. Each method has a default that does
/// nothing.
pub trait AskHandlers {
    /// The answer to [`Level::ask_dispense`](crate::blocks::Level::ask_dispense)
    /// (`#[orewyn::dispense_answered]`). `at`, `facing` and `item` are what was asked.
    /// `None` where no plugin claims the block, or the one that does lets the item be.
    #[cfg(orewyn_blocks)]
    fn dispense_answered(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _facing: u8,
        _item: &str,
        _answer: Option<crate::blocks::Dispense>,
    ) {
    }

    /// The answer to [`Level::ask_build`](crate::blocks::Level::ask_build)
    /// (`#[orewyn::build_answered]`). `at` and `head` are what was asked. True if something
    /// was built, which uses up the head.
    #[cfg(orewyn_blocks)]
    fn build_answered(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _head: crate::blocks::BlockState,
        _taken: bool,
    ) {
    }

    /// The answer to [`Level::ask_mob_tool`](crate::blocks::Level::ask_mob_tool)
    /// (`#[orewyn::mob_tool_answered]`). `at` and `tool` are what was asked. `wear` is the
    /// durability that the tool loses, or `None` where it took nothing.
    #[cfg(orewyn_blocks)]
    fn mob_tool_answered(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _tool: crate::blocks::MobTool,
        _wear: Option<u32>,
    ) {
    }
}
