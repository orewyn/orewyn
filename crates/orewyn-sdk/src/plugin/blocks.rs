//! What a plugin does for the blocks that it claims. `#[orewyn::handlers]` writes this trait
//! next to [`Handlers`](super::Handlers).

use super::{CompostHandlers, StationHandlers, StrikeHandlers};
#[cfg(orewyn_blocks)]
use crate::{BlockPos, blocks::Level, ctx::Ctx};

/// The block hooks of a plugin. Every method has a default that does nothing.
pub trait BlockHandlers: CompostHandlers + StationHandlers + StrikeHandlers {
    /// A random tick of a claimed block (`#[orewyn::random_tick]`, `block-plugin` world).
    #[cfg(orewyn_blocks)]
    fn random_tick(&mut self, _ctx: &mut Ctx, _level: &mut Level<'_>, _at: BlockPos) {}

    /// A weather tick picked a column (`#[orewyn::weather_tick]`), for the plugin that holds
    /// the weather ticks. `at` is the first free block above the ground.
    #[cfg(orewyn_blocks)]
    fn weather_tick(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _falls: crate::blocks::Falls,
    ) {
    }

    /// A scheduled tick of a claimed block is due (`#[orewyn::scheduled_tick]`).
    #[cfg(orewyn_blocks)]
    fn scheduled_tick(&mut self, _ctx: &mut Ctx, _level: &mut Level<'_>, _at: BlockPos) {}

    /// A neighbour of a claimed block changed (`#[orewyn::neighbour_changed]`). `source` is
    /// the default state of the block that caused the update. As in vanilla, a set with
    /// updates names the old block. `setblock` and `fill` name the new one, but their
    /// `destroy` mode also names the one that it broke.
    #[cfg(orewyn_blocks)]
    fn neighbour_changed(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _source: crate::blocks::BlockState,
    ) {
    }

    /// A claimed block takes its shape from the neighbour on `side` (`#[orewyn::shape_changed]`).
    #[cfg(orewyn_blocks)]
    fn shape_changed(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _side: crate::blocks::Side,
    ) {
    }

    /// The tick of a claimed block entity, in every game tick (`#[orewyn::block_entity_tick]`).
    #[cfg(orewyn_blocks)]
    fn block_entity_tick(&mut self, _ctx: &mut Ctx, _level: &mut Level<'_>, _at: BlockPos) {}

    /// An entity is in a claimed block, or passed through it within the tick
    /// (`#[orewyn::entity_inside]`).
    #[cfg(orewyn_blocks)]
    fn entity_inside(&mut self, _ctx: &mut Ctx, _level: &mut Level<'_>, _at: BlockPos) {}

    /// A player or a mob is on a claimed block, in each tick that it is
    /// (`#[orewyn::stepped_on]`). `sneaking` is for a player only.
    #[cfg(orewyn_blocks)]
    fn stepped_on(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _who: &crate::events::HitTarget,
        _sneaking: bool,
    ) {
    }

    /// A player or a mob landed on a claimed block after a fall of `fallen` blocks
    /// (`#[orewyn::fallen_on]`).
    #[cfg(orewyn_blocks)]
    fn fallen_on(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _who: &crate::events::HitTarget,
        _fallen: f64,
    ) {
    }

    /// Claimed powder snow put out `who`, a burning player, mob or arrow
    /// (`#[orewyn::doused]`). The core melts nothing. `may_interact` says whether the one who
    /// burned can change the block.
    #[cfg(orewyn_blocks)]
    fn doused(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _who: &crate::events::HitTarget,
        _may_interact: bool,
    ) {
    }

    /// A claimed block was set where `old` was (`#[orewyn::placed]`).
    #[cfg(orewyn_blocks)]
    fn placed(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _old: crate::blocks::BlockState,
    ) {
    }

    /// A claimed block, `old`, is gone (`#[orewyn::removed]`).
    #[cfg(orewyn_blocks)]
    fn removed(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _old: crate::blocks::BlockState,
    ) {
    }

    /// A block event of a claimed block is due (`#[orewyn::block_event]`).
    #[cfg(orewyn_blocks)]
    fn block_event(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _id: u8,
        _param: u8,
    ) {
    }

    /// The call that the plugin asked for with [`Ctx::visit`] (`#[orewyn::visited]`). `at`
    /// is the position that it named, which need not hold a claimed block.
    #[cfg(orewyn_blocks)]
    fn visited(&mut self, _ctx: &mut Ctx, _level: &mut Level<'_>, _at: BlockPos) {}

    /// A moving block at a claimed block goes on (`#[orewyn::moving_tick]`).
    #[cfg(orewyn_blocks)]
    fn moving_tick(&mut self, _ctx: &mut Ctx, _level: &mut Level<'_>, _at: BlockPos) {}

    /// Bone meal reaches a claimed block (`#[orewyn::bone_meal]`). Return true to take it.
    #[cfg(orewyn_blocks)]
    fn bone_meal(&mut self, _ctx: &mut Ctx, _level: &mut Level<'_>, _at: BlockPos) -> bool {
        false
    }

    /// A plugin asks for the tree of a claimed block with [`Ctx::grow_tree`]
    /// (`#[orewyn::grow_tree]`, claim `grow-tree`). Return true if something grew.
    #[cfg(orewyn_blocks)]
    fn grow_tree(&mut self, _ctx: &mut Ctx, _level: &mut Level<'_>, _at: BlockPos) -> bool {
        false
    }

    /// A player or a dispenser sets a claimed block that can complete a pattern of blocks
    /// (`#[orewyn::built]`, claim `build`). `head` is its state. A dispenser has not set it
    /// yet, so read the block at `at` as `head`. `player` is who set it, `None` for a
    /// dispenser. Return true to take it. The core then builds no golem or wither of its
    /// own, and a dispenser uses up its item.
    #[cfg(orewyn_blocks)]
    fn built(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _head: crate::blocks::BlockState,
        _player: Option<crate::handles::PlayerHandle>,
    ) -> bool {
        false
    }

    /// `#[orewyn::use_block]`: a cost takes the right click, `None` leaves it.
    #[cfg(orewyn_blocks)]
    fn use_block(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _used: crate::blocks::BlockUse,
        _item: &str,
    ) -> Option<crate::blocks::ItemCost> {
        None
    }

    /// A player hits the claimed block at `at` (`#[orewyn::hit_block]`): the start of a dig
    /// that the instance accepts, in survival or adventure mode. The block is still there,
    /// also when the hit then breaks it at once.
    #[cfg(orewyn_blocks)]
    fn hit_block(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _player: crate::handles::PlayerHandle,
    ) {
    }

    /// A dispenser that faces the claimed block at `at` gives out `item`
    /// (`#[orewyn::dispensed]`). `facing` is the way it faces: down, up, north, south, west,
    /// east. Return what the block does with the item, or `None` to let the dispenser go on as
    /// for any block.
    #[cfg(orewyn_blocks)]
    fn dispensed(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _facing: u8,
        _item: &str,
    ) -> Option<crate::blocks::Dispense> {
        None
    }

    /// A player right-clicks a claimed block (`#[orewyn::hold_use]`, claim `held-use`). Return
    /// a number above 0 to take the use and hold the item on the block for that many ticks at
    /// most. It is asked before `use_block`, also of a sneaking player.
    #[cfg(orewyn_blocks)]
    fn hold_use(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _used: crate::blocks::BlockUse,
        _item: &str,
    ) -> u32 {
        0
    }

    /// Each tick that a player still holds (`#[orewyn::held_use]`). `at` is the block looked at
    /// now. Return the durability that the item loses.
    #[cfg(orewyn_blocks)]
    fn held_use(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _held: crate::blocks::HeldUse,
        _item: &str,
    ) -> u32 {
        0
    }

    /// A hold ended (`#[orewyn::held_use_ended]`): let go, looked away, another item, or the
    /// ticks ran out. `at` and `held` are those of the last tick.
    #[cfg(orewyn_blocks)]
    fn held_use_ended(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _held: crate::blocks::HeldUse,
        _item: &str,
    ) {
    }
}
