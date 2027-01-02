//! What a plugin answers for the station blocks that it claims. `#[orewyn::handlers]` writes
//! this trait next to [`Handlers`](super::Handlers).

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
#[cfg(orewyn_blocks)]
use crate::recipe::Crafted;

/// The station hooks of a plugin. Every method has a default that answers nothing.
pub trait StationHandlers {
    /// What a claimed furnace or campfire makes of one input (`#[orewyn::smelt]`).
    #[cfg(orewyn_blocks)]
    fn smelt(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _input: &Item,
    ) -> Option<Smelted> {
        None
    }

    /// What a claimed brewing stand makes of its bottles (`#[orewyn::brew]`).
    #[cfg(orewyn_blocks)]
    fn brew(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _ingredient: &Item,
        _bottles: &[Option<Item>; 3],
    ) -> Option<Brewed> {
        None
    }

    /// The buttons of a claimed enchanting table, top first (`#[orewyn::enchant_offers]`).
    #[cfg(orewyn_blocks)]
    fn enchant_offers(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _player: PlayerHandle,
        _item: &Item,
        _seed: u32,
    ) -> [Option<EnchantOffer>; 3] {
        [None, None, None]
    }

    /// What a crafting grid makes that no recipe takes (`#[orewyn::craft]`), for a plugin
    /// that names an item of the grid in `crafting`. `grid` has 4 cells or 9, row by row from
    /// the top left, one of each item.
    #[cfg(orewyn_blocks)]
    fn craft(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _grid: &[Option<Item>],
    ) -> Option<Crafted> {
        None
    }

    /// What a claimed smithing table makes (`#[orewyn::smith]`). `items` are the template,
    /// the base and the addition, one of each.
    #[cfg(orewyn_blocks)]
    fn smith(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _items: &[Option<Item>; 3],
    ) -> Option<Item> {
        None
    }

    /// What a claimed anvil makes and what it costs (`#[orewyn::forge]`).
    #[cfg(orewyn_blocks)]
    fn forge(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _forging: &Forging,
    ) -> Option<Forged> {
        None
    }

    /// What a claimed grindstone makes and what experience that gives
    /// (`#[orewyn::grind]`). `items` are the top and the bottom slot, each with its count.
    #[cfg(orewyn_blocks)]
    fn grind(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _items: &[Option<Item>; 2],
    ) -> Option<Ground> {
        None
    }

    /// What a claimed loom makes with the chosen `pattern`, such as `minecraft:creeper`
    /// (`#[orewyn::weave]`). `items` are the banner, the dye and the pattern item, one of
    /// each.
    #[cfg(orewyn_blocks)]
    fn weave(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _items: &[Option<Item>; 3],
        _pattern: &str,
    ) -> Option<Item> {
        None
    }

    /// What a claimed cartography table does with its map (`#[orewyn::chart]`). `items` are
    /// the map and what is beside it, one of each.
    #[cfg(orewyn_blocks)]
    fn chart(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _items: &[Option<Item>; 2],
    ) -> Option<Charted> {
        None
    }

    /// What a claimed beacon gives to whom (`#[orewyn::beacon]`).
    #[cfg(orewyn_blocks)]
    fn beacon(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _beacon: &Beacon,
        _near: &[Nearby],
    ) -> Vec<Gift> {
        Vec::new()
    }

    /// What fills a claimed container that has a loot table (`#[orewyn::fill_loot]`). The
    /// default fills it as it is.
    #[cfg(orewyn_blocks)]
    fn fill_loot(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        fill: &ContainerFill,
    ) -> Option<ContainerLoot> {
        Some(fill.asked.clone())
    }

    /// What a claimed conduit with `frame` blocks gives to whom (`#[orewyn::conduit]`).
    #[cfg(orewyn_blocks)]
    fn conduit(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _frame: u8,
        _near: &[Nearby],
    ) -> Vec<Gift> {
        Vec::new()
    }
}
