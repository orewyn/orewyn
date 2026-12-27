//! The station hooks of an instance, which only the `block-plugin` world has.

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
use crate::plugin::StationHandlers;

/// The station hooks of a plugin. Not for plugin code.
pub trait StationInstance {
    /// See [`StationHandlers::smelt`].
    #[cfg(orewyn_blocks)]
    fn smelt(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        input: &crate::items::Item,
    ) -> Option<crate::blocks::Smelted>;
    /// See [`StationHandlers::brew`].
    #[cfg(orewyn_blocks)]
    fn brew(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        ingredient: &crate::items::Item,
        bottles: &[Option<crate::items::Item>; 3],
    ) -> Option<crate::blocks::Brewed>;
    /// See [`StationHandlers::enchant_offers`].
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
    /// See [`StationHandlers::smith`].
    #[cfg(orewyn_blocks)]
    fn smith(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        items: &[Option<crate::items::Item>; 3],
    ) -> Option<crate::items::Item>;
    /// See [`StationHandlers::forge`].
    #[cfg(orewyn_blocks)]
    fn forge(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        forging: &crate::blocks::Forging,
    ) -> Option<crate::blocks::Forged>;
}

impl<P: StationHandlers> StationInstance for P {
    #[cfg(orewyn_blocks)]
    fn smelt(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        input: &crate::items::Item,
    ) -> Option<crate::blocks::Smelted> {
        StationHandlers::smelt(self, ctx, level, at, input)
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
        StationHandlers::brew(self, ctx, level, at, ingredient, bottles)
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
        StationHandlers::enchant_offers(self, ctx, level, at, player, item, seed)
    }
    #[cfg(orewyn_blocks)]
    fn smith(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        items: &[Option<crate::items::Item>; 3],
    ) -> Option<crate::items::Item> {
        StationHandlers::smith(self, ctx, level, at, items)
    }
    #[cfg(orewyn_blocks)]
    fn forge(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        forging: &crate::blocks::Forging,
    ) -> Option<crate::blocks::Forged> {
        StationHandlers::forge(self, ctx, level, at, forging)
    }
}
