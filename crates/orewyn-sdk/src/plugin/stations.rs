//! The handlers of the claimed station blocks.

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;

/// What a plugin answers for the station blocks that it claims. Every method has a default
/// that makes nothing; `#[orewyn::handlers]` writes the ones that the plugin has.
pub trait StationHandlers {
    /// What a claimed furnace or campfire makes of one input (`#[orewyn::smelt]`).
    #[cfg(orewyn_blocks)]
    fn smelt(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _input: &crate::items::Item,
    ) -> Option<crate::blocks::Smelted> {
        None
    }

    /// What a claimed brewing stand makes of its bottles (`#[orewyn::brew]`).
    #[cfg(orewyn_blocks)]
    fn brew(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _ingredient: &crate::items::Item,
        _bottles: &[Option<crate::items::Item>; 3],
    ) -> Option<crate::blocks::Brewed> {
        None
    }

    /// The buttons of a claimed enchanting table, top first (`#[orewyn::enchant_offers]`).
    #[cfg(orewyn_blocks)]
    fn enchant_offers(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _player: crate::handles::PlayerHandle,
        _item: &crate::items::Item,
        _seed: u32,
    ) -> [Option<crate::blocks::EnchantOffer>; 3] {
        [None, None, None]
    }

    /// What a claimed smithing table makes of its template, base and addition, one of each
    /// (`#[orewyn::smith]`).
    #[cfg(orewyn_blocks)]
    fn smith(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _items: &[Option<crate::items::Item>; 3],
    ) -> Option<crate::items::Item> {
        None
    }

    /// What a claimed anvil makes and what it costs (`#[orewyn::forge]`).
    #[cfg(orewyn_blocks)]
    fn forge(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _forging: &crate::blocks::Forging,
    ) -> Option<crate::blocks::Forged> {
        None
    }
}
