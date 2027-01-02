//! The block hooks of an instance, which only the `block-plugin` world has.

use super::composts::CompostInstance;
use super::stations::StationInstance;
use super::strikes::StrikeInstance;
#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
use crate::plugin::BlockHandlers;

forwarded! {
    /// The block hooks of a plugin. Not for plugin code.
    trait BlockInstance: CompostInstance, StationInstance, StrikeInstance;
    impl for BlockHandlers => BlockHandlers;
    /// See [`BlockHandlers::random_tick`].
    #[cfg(orewyn_blocks)]
    fn random_tick(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`BlockHandlers::weather_tick`].
    #[cfg(orewyn_blocks)]
    fn weather_tick(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        falls: crate::blocks::Falls,
    );
    /// See [`BlockHandlers::scheduled_tick`].
    #[cfg(orewyn_blocks)]
    fn scheduled_tick(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`BlockHandlers::neighbour_changed`].
    #[cfg(orewyn_blocks)]
    fn neighbour_changed(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        source: crate::blocks::BlockState,
    );
    /// See [`BlockHandlers::shape_changed`].
    #[cfg(orewyn_blocks)]
    fn shape_changed(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        side: crate::blocks::Side,
    );
    /// See [`BlockHandlers::block_entity_tick`].
    #[cfg(orewyn_blocks)]
    fn block_entity_tick(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`BlockHandlers::visited`].
    #[cfg(orewyn_blocks)]
    fn visited(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`BlockHandlers::entity_inside`].
    #[cfg(orewyn_blocks)]
    fn entity_inside(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`BlockHandlers::stepped_on`].
    #[cfg(orewyn_blocks)]
    fn stepped_on(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        who: &crate::events::HitTarget,
        sneaking: bool,
    );
    /// See [`BlockHandlers::fallen_on`].
    #[cfg(orewyn_blocks)]
    fn fallen_on(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        who: &crate::events::HitTarget,
        fallen: f64,
    );
    /// See [`BlockHandlers::doused`].
    #[cfg(orewyn_blocks)]
    fn doused(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        who: &crate::events::HitTarget,
        may_interact: bool,
    );
    /// See [`BlockHandlers::placed`].
    #[cfg(orewyn_blocks)]
    fn placed(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        old: crate::blocks::BlockState,
    );
    /// See [`BlockHandlers::removed`].
    #[cfg(orewyn_blocks)]
    fn removed(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        old: crate::blocks::BlockState,
    );
    /// See [`BlockHandlers::block_event`].
    #[cfg(orewyn_blocks)]
    fn block_event(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        id: u8,
        param: u8,
    );
    /// See [`BlockHandlers::bone_meal`].
    #[cfg(orewyn_blocks)]
    fn bone_meal(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos) -> bool;
    /// See [`BlockHandlers::grow_tree`].
    #[cfg(orewyn_blocks)]
    fn grow_tree(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos) -> bool;
    /// See [`BlockHandlers::built`].
    #[cfg(orewyn_blocks)]
    fn built(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        head: crate::blocks::BlockState,
        player: Option<crate::handles::PlayerHandle>,
    ) -> bool;
    /// See [`BlockHandlers::moving_tick`].
    #[cfg(orewyn_blocks)]
    fn moving_tick(ctx: &mut Ctx, level: &mut crate::blocks::Level<'_>, at: crate::BlockPos);
    /// See [`BlockHandlers::use_block`].
    #[cfg(orewyn_blocks)]
    fn use_block(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        used: crate::blocks::BlockUse,
        item: &str,
    ) -> Option<crate::blocks::ItemCost>;
    /// See [`BlockHandlers::hit_block`].
    #[cfg(orewyn_blocks)]
    fn hit_block(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        player: crate::handles::PlayerHandle,
    );
    /// See [`BlockHandlers::dispensed`].
    #[cfg(orewyn_blocks)]
    fn dispensed(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        facing: u8,
        item: &str,
    ) -> Option<crate::blocks::Dispense>;
    /// See [`BlockHandlers::hold_use`].
    #[cfg(orewyn_blocks)]
    fn hold_use(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        used: crate::blocks::BlockUse,
        item: &str,
    ) -> u32;
    /// See [`BlockHandlers::held_use`].
    #[cfg(orewyn_blocks)]
    fn held_use(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        held: crate::blocks::HeldUse,
        item: &str,
    ) -> u32;
    /// See [`BlockHandlers::held_use_ended`].
    #[cfg(orewyn_blocks)]
    fn held_use_ended(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        held: crate::blocks::HeldUse,
        item: &str,
    );
}
