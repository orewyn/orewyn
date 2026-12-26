//! The block hooks of an instance, which only the `block-plugin` world has.

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
use crate::plugin::Handlers;

/// The block hooks of a plugin. Not for plugin code.
pub trait BlockInstance {
    /// See [`Handlers::random_tick`].
    #[cfg(orewyn_blocks)]
    fn random_tick(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    );
    /// See [`Handlers::scheduled_tick`].
    #[cfg(orewyn_blocks)]
    fn scheduled_tick(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    );
    /// See [`Handlers::neighbour_changed`].
    #[cfg(orewyn_blocks)]
    fn neighbour_changed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    );
    /// See [`Handlers::shape_changed`].
    #[cfg(orewyn_blocks)]
    fn shape_changed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    );
    /// See [`Handlers::entity_inside`].
    #[cfg(orewyn_blocks)]
    fn entity_inside(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    );
    /// See [`Handlers::placed`].
    #[cfg(orewyn_blocks)]
    fn placed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        old: crate::blocks::BlockState,
    );
    /// See [`Handlers::removed`].
    #[cfg(orewyn_blocks)]
    fn removed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        old: crate::blocks::BlockState,
    );
    /// See [`Handlers::block_event`].
    #[cfg(orewyn_blocks)]
    fn block_event(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        id: u8,
        param: u8,
    );
    /// See [`Handlers::use_block`].
    #[cfg(orewyn_blocks)]
    fn use_block(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        player: crate::handles::PlayerHandle,
        face: u8,
        hand: crate::events::Hand,
        item: &str,
    ) -> bool;
    /// See [`Handlers::smelt`].
    #[cfg(orewyn_blocks)]
    fn smelt(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        input: &crate::items::Item,
    ) -> Option<crate::blocks::Smelted>;
    /// See [`Handlers::brew`].
    #[cfg(orewyn_blocks)]
    fn brew(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        ingredient: &crate::items::Item,
        bottles: &[Option<crate::items::Item>; 3],
    ) -> Option<crate::blocks::Brewed>;
    /// See [`Handlers::enchant_offers`].
    #[cfg(orewyn_blocks)]
    fn enchant_offers(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        player: crate::handles::PlayerHandle,
        item: &crate::items::Item,
        seed: u32,
    ) -> [Option<crate::blocks::EnchantOffer>; 3];
}

impl<P: Handlers> BlockInstance for P {
    #[cfg(orewyn_blocks)]
    fn random_tick(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    ) {
        Handlers::random_tick(self, ctx, level, at);
    }
    #[cfg(orewyn_blocks)]
    fn scheduled_tick(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    ) {
        Handlers::scheduled_tick(self, ctx, level, at);
    }
    #[cfg(orewyn_blocks)]
    fn neighbour_changed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    ) {
        Handlers::neighbour_changed(self, ctx, level, at);
    }
    #[cfg(orewyn_blocks)]
    fn shape_changed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    ) {
        Handlers::shape_changed(self, ctx, level, at);
    }
    #[cfg(orewyn_blocks)]
    fn entity_inside(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    ) {
        Handlers::entity_inside(self, ctx, level, at);
    }
    #[cfg(orewyn_blocks)]
    fn placed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        old: crate::blocks::BlockState,
    ) {
        Handlers::placed(self, ctx, level, at, old);
    }
    #[cfg(orewyn_blocks)]
    fn removed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        old: crate::blocks::BlockState,
    ) {
        Handlers::removed(self, ctx, level, at, old);
    }
    #[cfg(orewyn_blocks)]
    fn block_event(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        id: u8,
        param: u8,
    ) {
        Handlers::block_event(self, ctx, level, at, id, param);
    }
    #[cfg(orewyn_blocks)]
    fn use_block(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        player: crate::handles::PlayerHandle,
        face: u8,
        hand: crate::events::Hand,
        item: &str,
    ) -> bool {
        Handlers::use_block(self, ctx, level, at, player, face, hand, item)
    }
    #[cfg(orewyn_blocks)]
    fn smelt(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        input: &crate::items::Item,
    ) -> Option<crate::blocks::Smelted> {
        Handlers::smelt(self, ctx, level, at, input)
    }
    #[cfg(orewyn_blocks)]
    fn brew(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        ingredient: &crate::items::Item,
        bottles: &[Option<crate::items::Item>; 3],
    ) -> Option<crate::blocks::Brewed> {
        Handlers::brew(self, ctx, level, at, ingredient, bottles)
    }
    #[cfg(orewyn_blocks)]
    fn enchant_offers(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        player: crate::handles::PlayerHandle,
        item: &crate::items::Item,
        seed: u32,
    ) -> [Option<crate::blocks::EnchantOffer>; 3] {
        Handlers::enchant_offers(self, ctx, level, at, player, item, seed)
    }
}
