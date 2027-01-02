//! The answers to a plugin's questions, which only the `block-plugin` world has.

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
use crate::plugin::AskHandlers;

forwarded! {
    /// The answers of a plugin. Not for plugin code.
    trait AskInstance;
    impl for AskHandlers => AskHandlers;
    /// See [`AskHandlers::dispense_answered`].
    #[cfg(orewyn_blocks)]
    fn dispense_answered(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        facing: u8,
        item: &str,
        answer: Option<crate::blocks::Dispense>,
    );
    /// See [`AskHandlers::build_answered`].
    #[cfg(orewyn_blocks)]
    fn build_answered(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        head: crate::blocks::BlockState,
        taken: bool,
    );
    /// See [`AskHandlers::mob_tool_answered`].
    #[cfg(orewyn_blocks)]
    fn mob_tool_answered(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        tool: crate::blocks::MobTool,
        wear: Option<u32>,
    );
}
