//! What the block that a projectile hit does: the plugin that claims its `projectile-hit`
//! says.

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::{BlockView as _, Pos};
use orewyn_shared::world::game_rules::{MOB_GRIEFING, PROJECTILES_CAN_BREAK_BLOCKS};
use orewyn_shared::world::packed;

use super::impact::face_of;
use super::{Shot, Struck, Thrown};
use crate::kernel::blocks::write::Editor;
use crate::kernel::claims::{Strike, StrikeOutcome};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Lets the block that the shot `id` hit answer the hit. Returns the signal of a target.
    pub(super) fn block_hit(
        &mut self,
        world: &str,
        id: EntityId,
        struck: Struck,
        shot: &Shot,
    ) -> Option<u8> {
        if let Some(owner) = self.station(world, struck.block, BlockHook::ProjectileHit) {
            return self.claimed_hit(world, owner, id, struck, shot);
        }
        let chunks = self.chunks.get_mut(world)?;
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        Editor::new(chunks, changed).struck(struck, shot.flight.is_arrow())
    }

    /// Asks the plugin of the number `owner` about the hit, and does what only the core can
    /// do in the shooter's name. Nothing where the plugin failed: the claim holds.
    fn claimed_hit(
        &mut self,
        world: &str,
        owner: u16,
        id: EntityId,
        struck: Struck,
        shot: &Shot,
    ) -> Option<u8> {
        let player = shot.owner.filter(|o| self.roster.has(*o));
        let rules = self.rules_of(world);
        // ponytail: spawn protection and the adventure mode of a player do not hold a
        // projectile back. Upgrade path: ask what a dig of the shooter asks.
        let may_interact = shot.owner.is_none() || player.is_some() || rules.bool(MOB_GRIEFING);
        let strike = Strike {
            at: packed::block(struck.block.into()),
            face: face_of(struck, shot.flight.met),
            point: struck.point,
            projectile: shot.kind.entity().to_owned(),
            speed: shot.flight.met.iter().map(|v| v * v).sum::<f64>().sqrt(),
            burns: shot.kind == Thrown::SmallFireball
                || shot.arrow.as_ref().is_some_and(|a| a.enchanted.burning),
            may_interact,
            breaks_blocks: rules.bool(PROJECTILES_CAN_BREAK_BLOCKS),
            shooter: player.map(|p| self.handles.ensure(p)),
        };
        let outcome = self.ask_strike(world, owner, strike);
        let mut signal = None;
        match outcome {
            StrikeOutcome::Nothing => {}
            StrikeOutcome::Prime => {
                self.edit(world, |editor| editor.light_tnt(struck.block, shot.owner));
            }
            StrikeOutcome::Break => self.break_by_shot(world, id, struck.block),
            StrikeOutcome::Rang => {
                if let Some(player) = player {
                    self.interacted(player, "bell_ring");
                }
            }
            StrikeOutcome::Signal(strength) => {
                signal = (strength > 0).then(|| strength.min(15));
            }
        }
        self.run_claimed();
        signal
    }

    /// Breaks the block at `pos`, with the loot of a block that the entity `id` broke.
    fn break_by_shot(&mut self, world: &str, id: EntityId, pos: Pos) {
        let Some(state) = self.chunks.get(world).and_then(|c| c.state(pos)) else {
            return;
        };
        // A chorus flower drops only when an entity broke it, which its table takes a
        // breaker for. The shot holds no tool.
        self.drop_block(world, pos, state, Some(id), None);
        self.edit(world, |editor| editor.remove_broken(pos));
    }

    fn edit(&mut self, world: &str, change: impl FnOnce(&mut Editor<'_>)) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        change(&mut Editor::new(chunks, changed));
    }
}
