//! The block hooks of an instance, which only the `block-plugin` world has.

use super::stations::StationInstance;
#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
use crate::plugin::Handlers;

forwarded! {
    /// The block hooks of a plugin. Not for plugin code.
    trait BlockInstance: StationInstance;
    impl for Handlers => Handlers;
    /// See [`Handlers::random_tick`].
    #[cfg(orewyn_blocks)]
    fn random_tick(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`Handlers::scheduled_tick`].
    #[cfg(orewyn_blocks)]
    fn scheduled_tick(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`Handlers::neighbour_changed`].
    #[cfg(orewyn_blocks)]
    fn neighbour_changed(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`Handlers::shape_changed`].
    #[cfg(orewyn_blocks)]
    fn shape_changed(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`Handlers::block_entity_tick`].
    #[cfg(orewyn_blocks)]
    fn block_entity_tick(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`Handlers::entity_inside`].
    #[cfg(orewyn_blocks)]
    fn entity_inside(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`Handlers::placed`].
    #[cfg(orewyn_blocks)]
    fn placed(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        old: crate::blocks::BlockState,
    );
    /// See [`Handlers::removed`].
    #[cfg(orewyn_blocks)]
    fn removed(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        old: crate::blocks::BlockState,
    );
    /// See [`Handlers::block_event`].
    #[cfg(orewyn_blocks)]
    fn block_event(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        id: u8,
        param: u8,
    );
    /// See [`Handlers::use_block`].
    #[cfg(orewyn_blocks)]
    fn use_block(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        used: crate::blocks::BlockUse,
        item: &str,
    ) -> bool;
}
