//! The station hooks of an instance, which only the `block-plugin` world has.

#[cfg(orewyn_blocks)]
use alloc::vec::Vec;

#[cfg(orewyn_blocks)]
use crate::BlockPos;
#[cfg(orewyn_blocks)]
use crate::blocks::{
    Beacon, Brewed, Charted, EnchantOffer, Forged, Forging, Gift, Ground, Level, Nearby, Smelted,
};
#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
#[cfg(orewyn_blocks)]
use crate::handles::PlayerHandle;
#[cfg(orewyn_blocks)]
use crate::items::Item;
use crate::plugin::StationHandlers;

/// The station hooks of a plugin, object-safe. Not for plugin code.
pub trait StationInstance {
    /// See [`StationHandlers::smelt`].
    #[cfg(orewyn_blocks)]
    fn smelt(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        input: &Item,
    ) -> Option<Smelted>;
    /// See [`StationHandlers::brew`].
    #[cfg(orewyn_blocks)]
    fn brew(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        ingredient: &Item,
        bottles: &[Option<Item>; 3],
    ) -> Option<Brewed>;
    /// See [`StationHandlers::enchant_offers`].
    #[cfg(orewyn_blocks)]
    fn enchant_offers(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        player: PlayerHandle,
        item: &Item,
        seed: u32,
    ) -> [Option<EnchantOffer>; 3];
    /// See [`StationHandlers::smith`].
    #[cfg(orewyn_blocks)]
    fn smith(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 3],
    ) -> Option<Item>;
    /// See [`StationHandlers::forge`].
    #[cfg(orewyn_blocks)]
    fn forge(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        forging: &Forging,
    ) -> Option<Forged>;
    /// See [`StationHandlers::grind`].
    #[cfg(orewyn_blocks)]
    fn grind(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 2],
    ) -> Option<Ground>;
    /// See [`StationHandlers::weave`].
    #[cfg(orewyn_blocks)]
    fn weave(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 3],
        pattern: &str,
    ) -> Option<Item>;
    /// See [`StationHandlers::chart`].
    #[cfg(orewyn_blocks)]
    fn chart(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 2],
    ) -> Option<Charted>;
    /// See [`StationHandlers::beacon`].
    #[cfg(orewyn_blocks)]
    fn beacon(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        beacon: &Beacon,
        near: &[Nearby],
    ) -> Vec<Gift>;
    /// See [`StationHandlers::conduit`].
    #[cfg(orewyn_blocks)]
    fn conduit(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        frame: u8,
        near: &[Nearby],
    ) -> Vec<Gift>;
}

impl<P: StationHandlers> StationInstance for P {
    #[cfg(orewyn_blocks)]
    fn smelt(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        input: &Item,
    ) -> Option<Smelted> {
        StationHandlers::smelt(self, ctx, level, at, input)
    }
    #[cfg(orewyn_blocks)]
    fn brew(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        ingredient: &Item,
        bottles: &[Option<Item>; 3],
    ) -> Option<Brewed> {
        StationHandlers::brew(self, ctx, level, at, ingredient, bottles)
    }
    #[cfg(orewyn_blocks)]
    fn enchant_offers(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        player: PlayerHandle,
        item: &Item,
        seed: u32,
    ) -> [Option<EnchantOffer>; 3] {
        StationHandlers::enchant_offers(self, ctx, level, at, player, item, seed)
    }
    #[cfg(orewyn_blocks)]
    fn smith(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 3],
    ) -> Option<Item> {
        StationHandlers::smith(self, ctx, level, at, items)
    }
    #[cfg(orewyn_blocks)]
    fn forge(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        forging: &Forging,
    ) -> Option<Forged> {
        StationHandlers::forge(self, ctx, level, at, forging)
    }
    #[cfg(orewyn_blocks)]
    fn grind(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 2],
    ) -> Option<Ground> {
        StationHandlers::grind(self, ctx, level, at, items)
    }
    #[cfg(orewyn_blocks)]
    fn weave(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 3],
        pattern: &str,
    ) -> Option<Item> {
        StationHandlers::weave(self, ctx, level, at, items, pattern)
    }
    #[cfg(orewyn_blocks)]
    fn chart(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 2],
    ) -> Option<Charted> {
        StationHandlers::chart(self, ctx, level, at, items)
    }
    #[cfg(orewyn_blocks)]
    fn beacon(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        beacon: &Beacon,
        near: &[Nearby],
    ) -> Vec<Gift> {
        StationHandlers::beacon(self, ctx, level, at, beacon, near)
    }
    #[cfg(orewyn_blocks)]
    fn conduit(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        frame: u8,
        near: &[Nearby],
    ) -> Vec<Gift> {
        StationHandlers::conduit(self, ctx, level, at, frame, near)
    }
}
