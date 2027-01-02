//! The station hooks of an instance, which only the `block-plugin` world has.

#[cfg(orewyn_blocks)]
use alloc::vec::Vec;

#[cfg(orewyn_blocks)]
use crate::BlockPos;
#[cfg(orewyn_blocks)]
use crate::blocks::{
    Beacon, Brewed, Charted, ContainerFill, EnchantOffer, Forged, Forging, Gift, Ground, Level,
    Nearby, Smelted,
};
#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
#[cfg(orewyn_blocks)]
use crate::handles::PlayerHandle;
#[cfg(orewyn_blocks)]
use crate::items::Item;
#[cfg(orewyn_blocks)]
use crate::loot::ContainerLoot;
use crate::plugin::StationHandlers;
#[cfg(orewyn_blocks)]
use crate::recipe::Crafted;

forwarded! {
    /// The station hooks of a plugin, object-safe. Not for plugin code.
    trait StationInstance;
    impl for StationHandlers => StationHandlers;
    /// See [`StationHandlers::smelt`].
    #[cfg(orewyn_blocks)]
    fn smelt(ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, input: &Item) -> Option<Smelted>;
    /// See [`StationHandlers::brew`].
    #[cfg(orewyn_blocks)]
    fn brew(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        ingredient: &Item,
        bottles: &[Option<Item>; 3],
    ) -> Option<Brewed>;
    /// See [`StationHandlers::enchant_offers`].
    #[cfg(orewyn_blocks)]
    fn enchant_offers(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        player: PlayerHandle,
        item: &Item,
        seed: u32,
    ) -> [Option<EnchantOffer>; 3];
    /// See [`StationHandlers::craft`].
    #[cfg(orewyn_blocks)]
    fn craft(ctx: &mut Ctx, level: &mut Level<'_>, grid: &[Option<Item>]) -> Option<Crafted>;
    /// See [`StationHandlers::smith`].
    #[cfg(orewyn_blocks)]
    fn smith(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 3],
    ) -> Option<Item>;
    /// See [`StationHandlers::forge`].
    #[cfg(orewyn_blocks)]
    fn forge(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        forging: &Forging,
    ) -> Option<Forged>;
    /// See [`StationHandlers::grind`].
    #[cfg(orewyn_blocks)]
    fn grind(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 2],
    ) -> Option<Ground>;
    /// See [`StationHandlers::weave`].
    #[cfg(orewyn_blocks)]
    fn weave(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 3],
        pattern: &str,
    ) -> Option<Item>;
    /// See [`StationHandlers::chart`].
    #[cfg(orewyn_blocks)]
    fn chart(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        items: &[Option<Item>; 2],
    ) -> Option<Charted>;
    /// See [`StationHandlers::beacon`].
    #[cfg(orewyn_blocks)]
    fn beacon(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        beacon: &Beacon,
        near: &[Nearby],
    ) -> Vec<Gift>;
    /// See [`StationHandlers::fill_loot`].
    #[cfg(orewyn_blocks)]
    fn fill_loot(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        fill: &ContainerFill,
    ) -> Option<ContainerLoot>;
    /// See [`StationHandlers::conduit`].
    #[cfg(orewyn_blocks)]
    fn conduit(
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        frame: u8,
        near: &[Nearby],
    ) -> Vec<Gift>;
}
